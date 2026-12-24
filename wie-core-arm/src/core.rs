use alloc::{borrow::ToOwned, boxed::Box, collections::BTreeMap, format, string::String, sync::Arc, vec, vec::Vec};
use core::{future::pending, mem::size_of, ops::Range, slice::from_ref};

use bytemuck::cast_slice;
use miniz_oxide::deflate::{CompressionLevel, compress_to_vec_zlib};
use spin::Mutex;

use wie_backend::{Options, ProfileCallback, ProfileSample, YieldFuture};
use wie_util::{ByteRead, ByteWrite, Result, WieError, read_generic, write_generic};

use crate::{
    Allocator, EmulatedFunction, ResultWriter, ThreadId,
    context::ArmCoreContext,
    engine::{Arm32CpuEngine, ArmEngine, ArmRegister, DebugInner, DebuggedArm32CpuEngine, EngineStopReason, MemoryPermission},
    function::{RegisteredFunction, RegisteredFunctionHolder},
    state::{ArmCoreState, CapturedThread, MemoryRange, ThreadStack},
    thread::ThreadState,
    thread_wrapper::ArmCoreThreadWrapper,
};

const GLOBAL_DATA_BASE: u32 = 0x7fff0000;
const FUNCTIONS_BASE: u32 = 0x71000000;
const FUNCTIONS_SIZE: usize = 0x10000;
const SVC_STUB_SIZE: u32 = 16;
const INSTRUCTIONS_PER_YIELD: u32 = 10_000;
pub const RUN_FUNCTION_LR: u32 = 0x7f000000;
pub const HEAP_BASE: u32 = 0x40000000;
pub const HEAP_SIZE: u32 = 0x10000000;

/// Limit on stack frames recorded per sample. Bounds memory and protects
/// against runaway loops if the R7 chain forms a cycle.
const PROFILE_MAX_STACK: usize = 32;
/// Flush the per-stack counter map every this many samples taken.
const PROFILE_FLUSH_INTERVAL: u32 = 1000;

struct ProfileState {
    samples: BTreeMap<Vec<u32>, u64>,
    counter: u32,
    callback: ProfileCallback,
}

pub(crate) struct ArmCoreInner {
    pub(crate) engine: Box<dyn ArmEngine>,
    instructions_remaining: u32,
    last_thread_id: ThreadId,
    running_thread: Option<ThreadId>,
    /// The error that ends the running thread.
    fault_error: Option<WieError>,
    /// The state at the first fault of a guest thread.
    fault_state: Option<ArmCoreState>,
    /// The lowest address of the loaded images.
    image_base: u32,
    svc_handlers: BTreeMap<u32, Arc<Box<dyn RegisteredFunction>>>,
    next_stub_address: u32,
    profile: Option<ProfileState>,
}

impl Drop for ArmCoreInner {
    fn drop(&mut self) {
        if let Some(mut profile) = self.profile.take() {
            let batch = drain_samples(&mut profile.samples);
            if !batch.is_empty() {
                (profile.callback)(batch);
            }
        }
    }
}

fn drain_samples(samples: &mut BTreeMap<Vec<u32>, u64>) -> Vec<ProfileSample> {
    core::mem::take(samples)
        .into_iter()
        .map(|(stack, count)| ProfileSample { stack, count })
        .collect()
}

#[derive(Clone)]
pub struct ArmCore {
    pub(crate) inner: Arc<Mutex<ArmCoreInner>>, // TODO can we change it to another lock like async-lock?
    threads: Arc<Mutex<BTreeMap<ThreadId, ThreadState>>>,
}

impl ArmCore {
    pub fn new(options: Options) -> Result<Self> {
        let Options {
            enable_gdbserver,
            aot,
            profile,
            ..
        } = options;
        let mut engine = if enable_gdbserver {
            Box::new(DebuggedArm32CpuEngine::new()) as Box<dyn ArmEngine>
        } else {
            Box::new(Arm32CpuEngine::with_backend(aot))
        };

        engine.mem_map(FUNCTIONS_BASE, FUNCTIONS_SIZE, MemoryPermission::ReadExecute);
        engine.mem_map(GLOBAL_DATA_BASE, 0x4000, MemoryPermission::ReadWriteExecute);

        let profile = profile.map(|callback| ProfileState {
            samples: BTreeMap::new(),
            counter: 0,
            callback,
        });

        let inner = ArmCoreInner {
            engine,
            instructions_remaining: INSTRUCTIONS_PER_YIELD,
            last_thread_id: 0,
            running_thread: None,
            fault_error: None,
            fault_state: None,
            image_base: u32::MAX,
            svc_handlers: BTreeMap::new(),
            next_stub_address: FUNCTIONS_BASE,
            profile,
        };

        let result = Self {
            inner: Arc::new(Mutex::new(inner)),
            threads: Arc::new(Mutex::new(BTreeMap::new())),
        };

        if enable_gdbserver {
            crate::gdb::start(result.clone())?;
        }

        Ok(result)
    }

    pub(crate) fn debug_inner(&self) -> Option<Arc<DebugInner>> {
        let inner = self.inner.lock();

        inner
            .engine
            .as_any()
            .downcast_ref::<DebuggedArm32CpuEngine>()
            .map(|engine| engine.debug_inner())
    }

    pub fn load(&mut self, data: &[u8], address: u32, map_size: usize) -> Result<()> {
        let mut inner = self.inner.lock();

        inner
            .engine
            .mem_map(address, map_size.next_multiple_of(0x1000), MemoryPermission::ReadWriteExecute);
        inner.engine.mem_write(address, data)?;
        inner.engine.record_image(address, data.len());
        inner.image_base = inner.image_base.min(address);

        Ok(())
    }

    pub async fn prepare_execution(&mut self) -> Result<()> {
        let preparation = self.inner.lock().engine.begin_preparation()?;
        if let Some(preparation) = preparation {
            let result = preparation.await;
            self.inner.lock().engine.finish_preparation(result);
        }
        Ok(())
    }

    pub fn is_preparing(&self) -> bool {
        self.inner.lock().engine.is_preparing()
    }

    pub fn run_in_thread<F, Fut>(&self, entry: F) -> Result<ArmCoreThreadWrapper>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let state = ThreadState::new(self.clone())?;

        let thread_id = {
            let mut inner = self.inner.lock();

            let thread_id = inner.last_thread_id + 1;
            inner.last_thread_id += 1;

            thread_id
        };
        self.threads.lock().insert(thread_id, state);

        tracing::info!("Create thread: {thread_id}");

        ArmCoreThreadWrapper::new(self.clone(), thread_id, entry)
    }

    /// Takes the state at the fault that ended a guest thread, as the zlib-compressed bytes of `ArmCoreState::to_bytes`.
    pub fn take_fault_dump(&mut self) -> Option<Vec<u8>> {
        let state = self.inner.lock().fault_state.take()?;
        Some(compress_to_vec_zlib(&state.to_bytes(), CompressionLevel::DefaultLevel as u8))
    }

    pub fn delete_thread_context(&self, thread_id: ThreadId) {
        tracing::info!("Terminate thread: {thread_id}");

        // Release the thread lock before freeing its stack.
        let _thread_state = self.threads.lock().remove(&thread_id);
    }

    pub fn enter_thread_context(&self, thread_id: ThreadId) -> ThreadContextGuard {
        ThreadContextGuard::new(self.clone(), thread_id)
    }

    pub fn read_thread_context(&self, thread_id: ThreadId) -> Result<ArmCoreContext> {
        let context = self.threads.lock().get(&thread_id).unwrap().context;

        Ok(context)
    }

    pub fn write_thread_context(&mut self, thread_id: ThreadId, context: &ArmCoreContext) {
        self.threads.lock().get_mut(&thread_id).unwrap().context = *context;
    }

    pub fn get_thread_ids(&self) -> Vec<ThreadId> {
        self.threads.lock().keys().cloned().collect()
    }

    /// Allocates a stack that the current guest thread may switch to. Nested switches
    /// follow allocation order. Keep the handle alive until the thread switches back.
    pub fn allocate_alternate_stack(&mut self, size: u32) -> Result<AlternateStack> {
        let sp = self.save_context().sp;
        let thread_id = self
            .threads
            .lock()
            .iter()
            .find(|(_, thread)| thread.stacks().any(|range| (range.start..=range.end).contains(&sp)))
            .map(|(&id, _)| id)
            .ok_or_else(|| WieError::FatalError(format!("No ARM thread stack contains SP {sp:#x}")))?;
        let base = Allocator::alloc(self, size)?;
        let range = base..((base + size) & !7);
        self.threads.lock().get_mut(&thread_id).unwrap().alternate_stacks.push(range.clone());
        Ok(AlternateStack {
            core: self.clone(),
            thread_id,
            range,
            size,
        })
    }

    /// Reads registers and live stack words from the current and suspended ARM threads.
    pub fn stack_words(&self) -> Result<Vec<u32>> {
        let current = self.save_context();
        let mut words = cast_slice::<ArmCoreContext, u32>(from_ref(&current)).to_vec();
        for thread in self.threads.lock().values() {
            let stacks = thread.stacks();
            let (context, active) = if let Some(active) = stacks.clone().position(|range| (range.start..=range.end).contains(&current.sp)) {
                (&current, active)
            } else {
                let context = &thread.context;
                words.extend_from_slice(cast_slice::<ArmCoreContext, u32>(from_ref(context)));
                let active = stacks.clone().position(|range| (range.start..=range.end).contains(&context.sp));
                (context, active.ok_or(WieError::InvalidMemoryAccess(context.sp))?)
            };
            for (index, range) in stacks.take(active + 1).enumerate() {
                // A guest switch does not expose the suspended SP to the core. Scan the
                // whole preceding stack conservatively while the alternate stack is live.
                let start = if index == active { context.sp } else { range.start };
                if start != range.end {
                    let mut stack = vec![0; (range.end - start) as usize];
                    self.read_bytes(start, &mut stack)?;
                    words.extend(stack.as_chunks::<4>().0.iter().map(|word| u32::from_le_bytes(*word)));
                }
            }
        }
        Ok(words)
    }

    fn sample_profile(&self) {
        let mut inner = self.inner.lock();
        if inner.profile.is_none() {
            return;
        }
        let pc = inner.engine.reg_read(ArmRegister::PC);
        let mut stack = vec![pc];
        let mut r7 = inner.engine.reg_read(ArmRegister::R7);
        for _ in 0..PROFILE_MAX_STACK {
            // Thumb frame: [saved R7 | saved LR] at [r7].
            let mut buf = [0u8; 8];
            if inner.engine.mem_read(r7, 8, &mut buf).is_err() {
                break;
            }
            let prev_r7 = u32::from_le_bytes(buf[0..4].try_into().unwrap());
            let lr = u32::from_le_bytes(buf[4..8].try_into().unwrap());
            // Heuristic stop: zero/null frame or non-Thumb LR (we only ever
            // call into Thumb code from the guest).
            if prev_r7 == 0 || lr == 0 || lr & 1 == 0 {
                break;
            }
            stack.push(lr);
            if prev_r7 <= r7 {
                // R7 chain must walk upward; bail on any inversion to avoid loops.
                break;
            }
            r7 = prev_r7;
        }
        let profile = inner.profile.as_mut().unwrap();
        *profile.samples.entry(stack).or_insert(0) += 1;
        profile.counter = profile.counter.wrapping_add(1);
        if profile.counter >= PROFILE_FLUSH_INTERVAL {
            profile.counter = 0;
            let batch = drain_samples(&mut profile.samples);
            (profile.callback)(batch);
        }
    }

    pub async fn run_function<R>(&mut self, address: u32, params: &[u32]) -> Result<R>
    where
        R: RunFunctionResult<R>,
    {
        match self.run_function_inner(address, params).await {
            Err(error) => {
                self.record_fault(error)?;
                // `ArmCoreThreadWrapper::poll` ends the thread now, so that no caller can handle the error and go on.
                pending().await
            }
            result => result,
        }
    }

    /// Runs without yielding to application tasks or dispatching registered async handlers.
    /// The SVC callback owns result/return-PC writes using `ResultWriter`.
    /// CPU context is restored on success and error; guest memory writes are retained.
    pub fn run_function_sync<R>(&mut self, address: u32, params: &[u32], svc: impl FnMut(&mut ArmCore, u32) -> Result<()>) -> Result<R>
    where
        R: RunFunctionResult<R>,
    {
        let _context_guard = ContextGuard {
            core: self.clone(),
            context: self.save_context(),
        };
        self.run_function_sync_inner(address, params, svc).or_else(|error| {
            self.record_fault(error)?;
            Err(WieError::FatalError("The guest thread has faulted".into()))
        })
    }

    fn run_function_sync_inner<R>(&mut self, address: u32, params: &[u32], mut svc: impl FnMut(&mut ArmCore, u32) -> Result<()>) -> Result<R>
    where
        R: RunFunctionResult<R>,
    {
        self.prepare_function_call(address, params)?;

        loop {
            let result = self.inner.lock().engine.run(RUN_FUNCTION_LR, INSTRUCTIONS_PER_YIELD)?;
            match result.stop_reason {
                EngineStopReason::End => break,
                EngineStopReason::Yield if result.budget_consumed == INSTRUCTIONS_PER_YIELD => continue,
                EngineStopReason::Yield => {
                    return Err(WieError::FatalError(
                        "Debugger requested a thread switch during synchronous ARM execution".into(),
                    ));
                }
                EngineStopReason::Svc { category, lr, spsr } => {
                    {
                        let mut inner = self.inner.lock();
                        inner.engine.reg_write(ArmRegister::Cpsr, spsr);
                        inner.engine.reg_write(ArmRegister::PC, lr);
                    }
                    let svc_step = self
                        .debug_inner()
                        .and_then(|debug| debug.begin_svc_step().map(|thread_id| (debug, thread_id)));
                    let result = svc(self, category);
                    if let Some((debug, thread_id)) = svc_step {
                        debug.end_svc_step(thread_id, result.is_ok());
                    }
                    result?;
                }
            }
        }

        Ok(R::get(self))
    }

    fn prepare_function_call(&mut self, address: u32, params: &[u32]) -> Result<()> {
        let mut inner = self.inner.lock();

        if !params.is_empty() {
            inner.engine.reg_write(ArmRegister::R0, params[0]);
        }
        if params.len() > 1 {
            inner.engine.reg_write(ArmRegister::R1, params[1]);
        }
        if params.len() > 2 {
            inner.engine.reg_write(ArmRegister::R2, params[2]);
        }
        if params.len() > 3 {
            inner.engine.reg_write(ArmRegister::R3, params[3]);
        }
        if params.len() > 4 {
            for param in params[4..].iter().rev() {
                let sp: u32 = inner.engine.reg_read(ArmRegister::SP) - 4;

                inner.engine.mem_write(sp, &param.to_le_bytes())?;
                inner.engine.reg_write(ArmRegister::SP, sp);
            }
        }

        inner.engine.reg_write(ArmRegister::PC, address);
        inner.engine.reg_write(ArmRegister::LR, RUN_FUNCTION_LR);

        let cpsr = inner.engine.reg_read(ArmRegister::Cpsr);
        let new_cpsr = (cpsr & !0x3f) | 0x1f | ((address & 1) << 5);
        inner.engine.reg_write(ArmRegister::Cpsr, new_cpsr);

        Ok(())
    }

    async fn run_function_inner<R>(&mut self, address: u32, params: &[u32]) -> Result<R>
    where
        R: RunFunctionResult<R>,
    {
        // Keep suspended registers on the guest stack so native roots remain visible during nested calls.
        let saved_context = {
            let context = self.save_context();
            let address = context.sp.wrapping_sub(size_of::<ArmCoreContext>() as u32) & !7;
            write_generic(self, address, context)?;
            self.inner.lock().engine.reg_write(ArmRegister::SP, address);
            address
        };
        self.prepare_function_call(address, params)?;

        loop {
            let (result, should_yield) = {
                let mut inner = self.inner.lock();
                let budget = inner.instructions_remaining;
                let result = inner.engine.run(RUN_FUNCTION_LR, budget)?;
                inner.instructions_remaining -= result.budget_consumed;
                let exhausted = inner.instructions_remaining == 0;
                if exhausted {
                    inner.instructions_remaining = INSTRUCTIONS_PER_YIELD;
                }
                let should_yield = exhausted || matches!(result.stop_reason, EngineStopReason::Yield);
                (result.stop_reason, should_yield)
            };

            self.sample_profile();

            let svc_step = if let EngineStopReason::Svc { lr, spsr, .. } = result {
                // Leave exception mode before yielding: thread contexts do not save banked SVC registers.
                {
                    let mut inner = self.inner.lock();
                    inner.engine.reg_write(ArmRegister::Cpsr, spsr);
                    inner.engine.reg_write(ArmRegister::PC, lr);
                }
                // Nested ARM calls remain part of this handler's single step.
                self.debug_inner()
                    .and_then(|debug| debug.begin_svc_step().map(|thread_id| (debug, thread_id)))
            } else {
                None
            };

            if should_yield {
                YieldFuture::new().await;
            }

            match result {
                EngineStopReason::End => break,
                EngineStopReason::Yield => continue,
                EngineStopReason::Svc { category, .. } => {
                    let function = {
                        let inner = self.inner.lock();
                        inner
                            .svc_handlers
                            .get(&category)
                            .cloned()
                            .ok_or_else(|| WieError::FatalError(format!("Unknown SVC handler category: {category}")))?
                    };

                    let mut self1 = self.clone();
                    let result = function.call(&mut self1).await;
                    if let Some((debug, thread_id)) = svc_step {
                        debug.end_svc_step(thread_id, result.is_ok());
                    }
                    result?;
                }
            }
        }

        let result = R::get(self);
        let previous_context = read_generic(self, saved_context)?;
        self.restore_context(&previous_context);
        Ok(result)
    }

    /// Records a fault, which ends the running thread. Returns the error if it is no fault but a Java exception, or if the
    /// guest code runs outside a thread.
    fn record_fault(&self, error: WieError) -> Result<()> {
        let in_thread = self.inner.lock().running_thread.is_some();
        if !in_thread || matches!(error, WieError::JavaException(_) | WieError::JavaExceptionUnwind { .. }) {
            return Err(error);
        }

        let context = self.dump_reg_stack();
        let error = match error {
            WieError::Unimplemented(message) => WieError::Unimplemented(format!("{message}{context}")),
            WieError::FatalError(message) => WieError::FatalError(format!("{message}{context}")),
            error => WieError::FatalError(format!("{error}{context}")),
        };
        self.inner.lock().fault_error.get_or_insert(error);
        let state = self.capture_state()?;
        self.inner.lock().fault_state.get_or_insert(state);
        Ok(())
    }

    /// Takes the error of a fault that the running thread has had since the last call.
    pub fn take_fault_error(&self) -> Option<WieError> {
        self.inner.lock().fault_error.take()
    }

    fn capture_state(&self) -> Result<ArmCoreState> {
        // The engine holds the registers of the running thread. `ThreadState` has them from the last switch.
        let running_context = self.save_context();
        let running_thread = self.inner.lock().running_thread;
        let threads = self
            .threads
            .lock()
            .iter()
            .map(|(&id, thread)| CapturedThread {
                id: id as u32,
                context: if Some(id) == running_thread { running_context } else { thread.context },
            })
            .collect();
        let stacks = self
            .threads
            .lock()
            .iter()
            .flat_map(|(&id, thread)| {
                thread.stacks().map(move |stack| ThreadStack {
                    thread_id: id as u32,
                    start: stack.start,
                    end: stack.end,
                })
            })
            .collect();

        let mut inner = self.inner.lock();
        let mut memory_ranges = Vec::new();
        let mut memory = Vec::new();
        for range in inner.engine.mapped_ranges() {
            let address = range.start as u32;
            let size = (range.end - range.start) as usize;
            let offset = memory.len();
            memory.resize(offset + size, 0);
            inner.engine.mem_read(address, size, &mut memory[offset..])?;
            memory_ranges.push(MemoryRange { address, size: size as u32 });
        }

        Ok(ArmCoreState {
            running_thread,
            threads,
            stacks,
            memory_ranges,
            memory,
        })
    }

    pub fn register_svc_handler<F, C, R, P>(&mut self, category: u32, handler: F, context: &C) -> Result<()>
    where
        F: EmulatedFunction<C, R, P> + 'static + Sync + Send,
        C: Clone + 'static + Sync + Send,
        R: ResultWriter<R> + Sync + Send + 'static,
        P: Sync + Send + 'static,
    {
        let mut inner = self.inner.lock();

        if inner.svc_handlers.contains_key(&category) {
            return Err(WieError::FatalError(format!("SVC handler already registered for {category}")));
        }

        inner
            .svc_handlers
            .insert(category, Arc::new(Box::new(RegisteredFunctionHolder::new(handler, context))));

        Ok(())
    }

    pub fn unregister_svc_handlers(&self) {
        // The handlers' contexts can hold this core, so their destructors run outside the lock.
        let handlers = core::mem::take(&mut self.inner.lock().svc_handlers);
        drop(handlers);
    }

    pub fn make_svc_stub(&mut self, category: u32, id: impl Into<u32>) -> Result<u32> {
        let mut inner = self.inner.lock();
        let id = id.into();

        if !inner.svc_handlers.contains_key(&category) {
            return Err(WieError::FatalError(format!("Unknown SVC handler category: {category}")));
        }

        let address = inner.next_stub_address;
        if address + SVC_STUB_SIZE > FUNCTIONS_BASE + FUNCTIONS_SIZE as u32 {
            return Err(WieError::FatalError("SVC stub space exhausted".into()));
        }
        inner.next_stub_address += SVC_STUB_SIZE;

        let stub = [
            0x10,
            0xb4, // push {r4}
            0x02,
            0x4c, // ldr r4, [pc, #8]
            0xa4,
            0x46, // mov r12, r4
            0x10,
            0xbc, // pop {r4}
            category as u8,
            0xdf, // svc #category
            0x70,
            0x47, // bx lr
        ]
        .into_iter()
        .chain(id.to_le_bytes())
        .collect::<Vec<_>>();
        inner.engine.mem_write(address, &stub)?;

        tracing::trace!("Register SVC stub at {address:#x}, category={category}, id={id}");

        Ok(address + 1)
    }

    pub fn map(&mut self, address: u32, size: u32) -> Result<()> {
        tracing::trace!("Map address: {address:#x}, size: {size:#x}");

        let mut inner = self.inner.lock();

        inner.engine.mem_map(address, size as usize, MemoryPermission::ReadWrite);

        Ok(())
    }

    fn dump_reg_stack(&self) -> String {
        let image_base = self.inner.lock().image_base;
        format!(
            "\n{}\nPossible call stack:\n{}\nStack:\n{}\nPointed memory:\n{}",
            self.save_context(),
            self.dump_call_stack(image_base).unwrap(),
            self.dump_stack().unwrap(),
            self.dump_pointed_memory(image_base).unwrap()
        )
    }

    pub fn restore_context(&mut self, context: &ArmCoreContext) {
        let mut inner = self.inner.lock();

        inner.engine.reg_write(ArmRegister::R0, context.r0);
        inner.engine.reg_write(ArmRegister::R1, context.r1);
        inner.engine.reg_write(ArmRegister::R2, context.r2);
        inner.engine.reg_write(ArmRegister::R3, context.r3);
        inner.engine.reg_write(ArmRegister::R4, context.r4);
        inner.engine.reg_write(ArmRegister::R5, context.r5);
        inner.engine.reg_write(ArmRegister::R6, context.r6);
        inner.engine.reg_write(ArmRegister::R7, context.r7);
        inner.engine.reg_write(ArmRegister::R8, context.r8);
        inner.engine.reg_write(ArmRegister::SB, context.sb);
        inner.engine.reg_write(ArmRegister::SL, context.sl);
        inner.engine.reg_write(ArmRegister::FP, context.fp);
        inner.engine.reg_write(ArmRegister::IP, context.ip);
        inner.engine.reg_write(ArmRegister::SP, context.sp);
        inner.engine.reg_write(ArmRegister::LR, context.lr);
        inner.engine.reg_write(ArmRegister::PC, context.pc);
        inner.engine.reg_write(ArmRegister::Cpsr, context.cpsr);
    }

    pub fn save_context(&self) -> ArmCoreContext {
        let inner = self.inner.lock();

        ArmCoreContext {
            r0: inner.engine.reg_read(ArmRegister::R0),
            r1: inner.engine.reg_read(ArmRegister::R1),
            r2: inner.engine.reg_read(ArmRegister::R2),
            r3: inner.engine.reg_read(ArmRegister::R3),
            r4: inner.engine.reg_read(ArmRegister::R4),
            r5: inner.engine.reg_read(ArmRegister::R5),
            r6: inner.engine.reg_read(ArmRegister::R6),
            r7: inner.engine.reg_read(ArmRegister::R7),
            r8: inner.engine.reg_read(ArmRegister::R8),
            sb: inner.engine.reg_read(ArmRegister::SB),
            sl: inner.engine.reg_read(ArmRegister::SL),
            fp: inner.engine.reg_read(ArmRegister::FP),
            ip: inner.engine.reg_read(ArmRegister::IP),
            sp: inner.engine.reg_read(ArmRegister::SP),
            lr: inner.engine.reg_read(ArmRegister::LR),
            pc: inner.engine.reg_read(ArmRegister::PC),
            cpsr: inner.engine.reg_read(ArmRegister::Cpsr),
        }
    }

    pub fn read_pc_lr(&self) -> Result<(u32, u32)> {
        let inner = self.inner.lock();

        let lr = inner.engine.reg_read(ArmRegister::LR);
        let pc = inner.engine.reg_read(ArmRegister::PC);

        Ok((pc, lr))
    }

    pub fn write_return_value(&mut self, result: &[u32]) -> Result<()> {
        let mut inner = self.inner.lock();

        if !result.is_empty() {
            inner.engine.reg_write(ArmRegister::R0, result[0]);
        }
        if result.len() > 1 {
            inner.engine.reg_write(ArmRegister::R1, result[1]);
        }
        if result.len() > 2 {
            todo!() // TODO
        }

        Ok(())
    }

    pub fn set_next_pc(&mut self, pc: u32) -> Result<()> {
        let mut inner = self.inner.lock();

        inner.engine.reg_write(ArmRegister::PC, pc);

        let cpsr = inner.engine.reg_read(ArmRegister::Cpsr);
        let new_cpsr = if pc & 1 == 1 { cpsr | 0x20 } else { cpsr & !0x20 };
        inner.engine.reg_write(ArmRegister::Cpsr, new_cpsr);

        Ok(())
    }

    pub fn copy_bytes(&mut self, ptr_dst: u32, ptr_src: u32, len: u32) -> Result<()> {
        let mut buf = [0; 4096];
        let mut copied = 0;
        while copied < len {
            let chunk = ((len - copied) as usize).min(buf.len());
            let offset = if ptr_dst > ptr_src { len - copied - chunk as u32 } else { copied };
            self.read_bytes(ptr_src.wrapping_add(offset), &mut buf[..chunk])?;
            self.write_bytes(ptr_dst.wrapping_add(offset), &buf[..chunk])?;
            copied += chunk as u32;
        }
        Ok(())
    }

    pub fn fill_bytes(&mut self, ptr_dst: u32, value: u8, len: u32) -> Result<()> {
        let buf = [value; 4096];
        let mut offset: u32 = 0;
        while offset < len {
            let chunk = ((len - offset) as usize).min(buf.len());
            self.write_bytes(ptr_dst.wrapping_add(offset), &buf[..chunk])?;
            offset = offset.wrapping_add(chunk as u32);
        }
        Ok(())
    }

    pub fn read_param(&self, pos: usize) -> Result<u32> {
        let inner = self.inner.lock();

        let result = if pos == 0 {
            inner.engine.reg_read(ArmRegister::R0)
        } else if pos == 1 {
            inner.engine.reg_read(ArmRegister::R1)
        } else if pos == 2 {
            inner.engine.reg_read(ArmRegister::R2)
        } else if pos == 3 {
            inner.engine.reg_read(ArmRegister::R3)
        } else {
            let sp = inner.engine.reg_read(ArmRegister::SP);

            drop(inner);

            read_generic(self, sp + 4 * (pos as u32 - 4))?
        };

        Ok(result)
    }

    fn is_code_address(address: u32, image_base: u32) -> bool {
        // TODO image size temp

        (address % 2 == 1 && (image_base..image_base + 0x100000).contains(&address))
            || (FUNCTIONS_BASE..FUNCTIONS_BASE + FUNCTIONS_SIZE as u32).contains(&address)
    }

    fn format_callstack_address(address: u32, image_base: u32) -> String {
        let description = if (image_base..image_base + 0x100000).contains(&address) {
            format!("<Base>+{:#x}", address - image_base)
        } else if (FUNCTIONS_BASE..FUNCTIONS_BASE + FUNCTIONS_SIZE as u32).contains(&address) {
            "<Native function>".to_owned()
        } else {
            "<Unknown>".to_owned()
        };

        format!("{address:#x}: {description}\n")
    }

    fn dump_call_stack(&self, image_base: u32) -> Result<String> {
        let mut inner = self.inner.lock();

        let sp = inner.engine.reg_read(ArmRegister::SP);
        let pc = inner.engine.reg_read(ArmRegister::PC);
        let lr = inner.engine.reg_read(ArmRegister::LR);

        let mut call_stack = Self::format_callstack_address(pc, image_base);
        if lr != RUN_FUNCTION_LR && lr != 0 {
            call_stack += &Self::format_callstack_address(lr - 5, image_base);
        }

        for i in 0..128 {
            let address = sp + (i * 4);
            if !inner.engine.is_mapped(address, size_of::<u32>()) {
                break;
            }

            let mut value = [0; size_of::<u32>()];
            inner.engine.mem_read(address, size_of::<u32>(), &mut value)?;
            let value_u32 = u32::from_le_bytes(value);

            if value_u32 > 5 && Self::is_code_address(value_u32 - 4, image_base) {
                call_stack += &Self::format_callstack_address(value_u32 - 5, image_base);
            }
        }

        Ok(call_stack)
    }

    fn dump_stack(&self) -> Result<String> {
        let mut inner = self.inner.lock();

        let sp = inner.engine.reg_read(ArmRegister::SP);

        let mut result = String::new();
        for i in 0..16 {
            let address = sp + (i * 4);

            if !inner.engine.is_mapped(address, size_of::<u32>()) {
                break;
            }

            let mut value = [0; size_of::<u32>()];
            inner.engine.mem_read(address, size_of::<u32>(), &mut value)?;
            let value_u32 = u32::from_le_bytes(value);

            result += &format!("SP+{:#x}: {value_u32:#x}\n", i * 4);
        }

        Ok(result)
    }

    // Dumps from one word before each data pointer: allocators keep the block size there, which tells
    // what currently owns the block a stale pointer refers to.
    fn dump_pointed_memory(&self, image_base: u32) -> Result<String> {
        const WORDS: usize = 4;

        let mut inner = self.inner.lock();

        let registers = [
            ArmRegister::R0,
            ArmRegister::R1,
            ArmRegister::R2,
            ArmRegister::R3,
            ArmRegister::R4,
            ArmRegister::R5,
            ArmRegister::R6,
            ArmRegister::R7,
            ArmRegister::R8,
        ];
        let mut pointers = Vec::new();
        for (i, register) in registers.into_iter().enumerate() {
            pointers.push((format!("R{i}"), inner.engine.reg_read(register)));
        }

        let sp = inner.engine.reg_read(ArmRegister::SP);
        for i in 0..16 {
            let address = sp + (i * 4);
            if !inner.engine.is_mapped(address, size_of::<u32>()) {
                break;
            }

            let mut value = [0; size_of::<u32>()];
            inner.engine.mem_read(address, size_of::<u32>(), &mut value)?;
            pointers.push((format!("SP+{:#x}", i * 4), u32::from_le_bytes(value)));
        }

        let mut result = String::new();
        for (name, pointer) in pointers {
            let Some(start) = (pointer & !3).checked_sub(size_of::<u32>() as u32) else {
                continue;
            };
            if Self::is_code_address(pointer, image_base) || !inner.engine.is_mapped(start, WORDS * size_of::<u32>()) {
                continue;
            }

            let mut bytes = [0; WORDS * size_of::<u32>()];
            inner.engine.mem_read(start, bytes.len(), &mut bytes)?;
            let words = cast_slice::<u8, [u8; 4]>(&bytes)
                .iter()
                .map(|word| format!("{:#x}", u32::from_le_bytes(*word)))
                .collect::<Vec<_>>()
                .join(" ");

            result += &format!("{name} {start:#x}: {words}\n");
        }

        Ok(result)
    }
}

impl ByteRead for ArmCore {
    #[inline]
    fn read_bytes(&self, address: u32, result: &mut [u8]) -> wie_util::Result<usize> {
        let mut inner = self.inner.lock();

        let read = inner.engine.mem_read(address, result.len(), result)?;

        Ok(read)
    }
}

impl ByteWrite for ArmCore {
    fn write_bytes(&mut self, address: u32, data: &[u8]) -> wie_util::Result<()> {
        let mut inner = self.inner.lock();

        inner.engine.mem_write(address, data)?;

        Ok(())
    }
}

pub trait RunFunctionResult<R> {
    fn get(core: &ArmCore) -> R;
}

impl RunFunctionResult<u32> for u32 {
    fn get(core: &ArmCore) -> u32 {
        core.read_param(0).unwrap()
    }
}

impl RunFunctionResult<()> for () {
    fn get(_: &ArmCore) {}
}

struct ContextGuard {
    core: ArmCore,
    context: ArmCoreContext,
}

impl Drop for ContextGuard {
    fn drop(&mut self) {
        self.core.restore_context(&self.context);
    }
}

pub struct AlternateStack {
    core: ArmCore,
    thread_id: ThreadId,
    range: Range<u32>,
    size: u32,
}

impl AlternateStack {
    pub fn top(&self) -> u32 {
        self.range.end
    }
}

impl Drop for AlternateStack {
    fn drop(&mut self) {
        if let Some(thread) = self.core.threads.lock().get_mut(&self.thread_id) {
            thread.alternate_stacks.retain(|range| *range != self.range);
        }
        if let Err(error) = Allocator::free(&mut self.core, self.range.start, self.size) {
            tracing::error!("Failed to free alternate stack: {error}");
        }
    }
}

pub struct ThreadContextGuard {
    core: ArmCore,
    thread_id: ThreadId,
}

impl ThreadContextGuard {
    pub fn new(mut core: ArmCore, thread_id: ThreadId) -> Self {
        let context = core.threads.lock().get(&thread_id).unwrap().context;
        core.restore_context(&context);
        core.inner.lock().running_thread = Some(thread_id);

        if let Some(debug) = core.debug_inner() {
            debug.on_thread_entered(thread_id);
        }

        Self { core, thread_id }
    }
}

impl Drop for ThreadContextGuard {
    fn drop(&mut self) {
        let context = self.core.save_context();

        self.core.inner.lock().running_thread = None;
        self.core.threads.lock().get_mut(&self.thread_id).unwrap().context = context;

        if let Some(debug) = self.core.debug_inner() {
            debug.on_thread_exited(self.thread_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use core::{
        future::poll_fn,
        pin::pin,
        sync::atomic::{AtomicU32, Ordering},
        task::{Context, Poll, Waker},
    };

    use crate::{Allocator, EmulatedFunctionParam, SvcId, function::JumpTo};
    use wie_util::read_null_terminated_string_bytes;

    use super::*;

    fn context_registers(context: &ArmCoreContext) -> [u32; 17] {
        [
            context.r0,
            context.r1,
            context.r2,
            context.r3,
            context.r4,
            context.r5,
            context.r6,
            context.r7,
            context.r8,
            context.sb,
            context.sl,
            context.fp,
            context.ip,
            context.sp,
            context.lr,
            context.pc,
            context.cpsr,
        ]
    }

    #[test]
    fn synchronous_calls_restore_context_without_consuming_the_outer_budget() {
        let mut core = ArmCore::new(Options {
            profile: Some(Box::new(|_| panic!("synchronous calls must not sample the profiler"))),
            ..Default::default()
        })
        .unwrap();
        let mut code = vec![0xe2800001u32; 10_001]; // add r0, r0, #1
        code.push(0xe12fff1e); // bx lr
        core.load(cast_slice(&code), 0x1000, code.len() * 4).unwrap();
        core.map(0x10000, 0x10000).unwrap();
        let context = ArmCoreContext {
            r0: 10,
            r1: 11,
            r2: 12,
            r3: 13,
            r4: 14,
            r5: 15,
            r6: 16,
            r7: 17,
            r8: 18,
            sb: 19,
            sl: 20,
            fp: 21,
            ip: 22,
            sp: 0x20000,
            lr: 0x3001,
            pc: 0x4000,
            cpsr: 0xa000003f,
        };
        core.restore_context(&context);
        core.inner.lock().instructions_remaining = 5;
        let value = core.run_function_sync::<u32>(0x1000, &[0], |_, _| panic!("unexpected SVC")).unwrap();
        assert_eq!(value, 10_001);
        assert_eq!(context_registers(&core.save_context()), context_registers(&context));

        let async_calls = Arc::new(AtomicU32::new(0));
        core.register_svc_handler(1, count_inline_svc, &async_calls).unwrap();
        let target = core.make_svc_stub(1, 42u32).unwrap();
        let mut arguments = Vec::new();
        let value = core
            .run_function_sync::<u32>(target, &[1, 2, 3, 4, 5, 6], |core, category| {
                assert_eq!(category, 1);
                let id = SvcId::get(core, 0);
                assert_eq!(id.0, 42);
                assert_eq!(core.save_context().cpsr & 0x3f, 0x3f);
                for index in 0..6 {
                    arguments.push(core.read_param(index)?);
                }
                core.write_bytes(0x10000, &123u32.to_le_bytes())?;
                let (_, lr) = core.read_pc_lr()?;
                99u32.write(core, lr)
            })
            .unwrap();
        assert_eq!(value, 99);
        assert_eq!(arguments, [1, 2, 3, 4, 5, 6]);
        assert_eq!(read_generic::<u32, _>(&core, 0x10000).unwrap(), 123);
        assert_eq!(async_calls.load(Ordering::Relaxed), 0);
        assert_eq!(context_registers(&core.save_context()), context_registers(&context));
        let inner = core.inner.lock();
        assert_eq!(inner.instructions_remaining, 5);
        let profile = inner.profile.as_ref().unwrap();
        assert_eq!(profile.counter, 0);
        assert!(profile.samples.is_empty());
    }

    #[test]
    fn synchronous_call_errors_restore_context_including_partial_argument_setup() {
        let mut core = ArmCore::new(Options::default()).unwrap();
        core.map(0x10000, 0x10000).unwrap();
        let async_calls = Arc::new(AtomicU32::new(0));
        core.register_svc_handler(1, count_inline_svc, &async_calls).unwrap();
        let target = core.make_svc_stub(1, 0u32).unwrap();
        let mut context = core.save_context();
        context.r0 = 42;
        context.r1 = 43;
        context.sp = 0x20000;
        context.lr = 0x4001;
        context.cpsr = 0x6000001f;
        core.restore_context(&context);
        core.inner.lock().instructions_remaining = 5;

        let result = core.run_function_sync::<()>(target, &[1, 2, 3, 4, 5, 6], |core, category| {
            core.write_return_value(&[99, 98])?;
            Err(WieError::FatalError(format!("Unexpected synchronous SVC: {category}")))
        });
        assert!(matches!(result, Err(WieError::FatalError(message)) if message == "Unexpected synchronous SVC: 1"));
        assert_eq!(async_calls.load(Ordering::Relaxed), 0);
        assert_eq!(context_registers(&core.save_context()), context_registers(&context));

        let result = core.run_function_sync::<()>(0x20001, &[1, 2, 3, 4, 5, 6], |_, _| panic!("unexpected SVC"));
        assert!(matches!(result, Err(WieError::InvalidMemoryAccess(0x20000))));
        assert_eq!(context_registers(&core.save_context()), context_registers(&context));

        context.sp = 0x10004;
        core.restore_context(&context);
        let result = core.run_function_sync::<()>(target, &[1, 2, 3, 4, 5, 6], |_, _| panic!("argument setup must fail"));
        assert!(matches!(result, Err(WieError::InvalidMemoryAccess(0xfffc))));
        assert_eq!(read_generic::<u32, _>(&core, 0x10000).unwrap(), 6);
        assert_eq!(context_registers(&core.save_context()), context_registers(&context));
        assert_eq!(core.inner.lock().instructions_remaining, 5);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn synchronous_call_rejects_debugger_thread_switching() {
        extern crate std;

        let mut core = ArmCore::new(Options::default()).unwrap();
        let engine = DebuggedArm32CpuEngine::new();
        let debug = engine.debug_inner();
        core.inner.lock().engine = Box::new(engine);
        core.inner.lock().instructions_remaining = 5;
        core.load(&[0x70, 0x47], 0x1000, 2).unwrap(); // bx lr
        let context = core.save_context();
        debug.on_thread_entered(1);
        debug.resume(Vec::new(), Some(vec![2]));
        let (tx, rx) = crossbeam::channel::bounded(1);
        let runner = std::thread::spawn(move || {
            let result = core.run_function_sync::<()>(0x1001, &[1], |_, _| panic!("unexpected SVC"));
            tx.send((result, core)).unwrap();
        });
        let finished = rx.recv_timeout(std::time::Duration::from_secs(1));
        debug.resume(Vec::new(), None);
        runner.join().unwrap();
        let (result, core) = finished.unwrap();
        assert!(matches!(result, Err(WieError::FatalError(message)) if message.contains("thread switch")));
        assert_eq!(context_registers(&core.save_context()), context_registers(&context));
        assert_eq!(core.inner.lock().instructions_remaining, 5);
    }

    #[test]
    fn terminated_string_reads_use_normal_and_debug_engines() {
        for debug in [false, true] {
            let mut core = ArmCore::new(Options::default()).unwrap();
            if debug {
                core.inner.lock().engine = Box::new(DebuggedArm32CpuEngine::new());
            }
            core.load(&[], 0x10000, 0x10000).unwrap();
            assert!(core.inner.lock().engine.begin_preparation().unwrap().is_none());
            core.write_bytes(0x1fffc, b"end\0").unwrap();
            let reader: &dyn ByteRead = &core;
            assert_eq!(read_null_terminated_string_bytes(reader, 0x1fffc).unwrap(), b"end");
            assert!(read_null_terminated_string_bytes(reader, 0x1ffff).unwrap().is_empty());
            assert!(matches!(
                read_null_terminated_string_bytes(reader, 0),
                Err(WieError::InvalidMemoryAccess(0))
            ));
            core.write_bytes(0x1ffff, b"x").unwrap();
            assert!(matches!(
                read_null_terminated_string_bytes(&core, 0x1fffc),
                Err(WieError::InvalidMemoryAccess(0x20000))
            ));
            core.load(b"page\0", 0x20000, 5).unwrap();
            assert_eq!(read_null_terminated_string_bytes(&core, 0x1fffc).unwrap(), b"endxpage");
            core.load(b"raw\0", 0, 4).unwrap();
            assert!(matches!(
                read_null_terminated_string_bytes(&core, 0),
                Err(WieError::InvalidMemoryAccess(0))
            ));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn saved_thread_contexts_are_accessible_while_the_engine_is_locked() {
        extern crate std;

        let mut core = ArmCore::new(Options::default()).unwrap();
        crate::Allocator::init(&mut core).unwrap();
        let _thread = core.run_in_thread(|| async { Ok(()) }).unwrap();
        let mut context = core.read_thread_context(1).unwrap();
        context.r0 = 42;

        let mut observer = core.clone();
        let (tx, rx) = crossbeam::channel::bounded(1);
        let engine_guard = core.inner.lock();
        let reader = std::thread::spawn(move || {
            observer.write_thread_context(1, &context);
            tx.send((observer.read_thread_context(1).unwrap().r0, observer.get_thread_ids())).unwrap();
        });
        let result = rx.recv_timeout(std::time::Duration::from_secs(1));
        drop(engine_guard);
        reader.join().unwrap();
        assert_eq!(result.unwrap(), (42, vec![1]));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn scheduler_locking_yields_without_resetting_the_instruction_budget() {
        let mut core = ArmCore::new(Options::default()).unwrap();
        let engine = DebuggedArm32CpuEngine::new();
        let debug = engine.debug_inner();
        core.inner.lock().engine = Box::new(engine);
        Allocator::init(&mut core).unwrap();
        let _thread = core.run_in_thread(|| async { Ok(()) }).unwrap();
        let _context = core.enter_thread_context(1);
        core.inner.lock().instructions_remaining = 5;
        core.load(&[0x70, 0x47], 0x1000, 2).unwrap(); // bx lr
        debug.on_thread_entered(1);
        debug.resume(Vec::new(), Some(vec![2]));

        let observer = core.clone();
        let mut run = pin!(core.run_function::<()>(0x1001, &[]));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(run.as_mut().poll(&mut cx).is_pending());
        assert_eq!(observer.save_context().pc, 0x1000);
        assert_eq!(observer.inner.lock().instructions_remaining, 5);
        debug.resume(Vec::new(), None);
        assert!(matches!(run.as_mut().poll(&mut cx), Poll::Ready(Ok(()))));
        assert_eq!(observer.inner.lock().instructions_remaining, 4);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn interrupt_stops_a_thread_waiting_in_host_code() {
        extern crate std;

        let mut core = ArmCore::new(Options::default()).unwrap();
        let engine = DebuggedArm32CpuEngine::new();
        let debug = engine.debug_inner();
        core.inner.lock().engine = Box::new(engine);
        crate::Allocator::init(&mut core).unwrap();
        let calls = Arc::new(AtomicU32::new(0));
        let observed = calls.clone();
        let mut task = Box::pin(
            core.run_in_thread(move || async move {
                loop {
                    calls.fetch_add(1, Ordering::Relaxed);
                    YieldFuture::new().await;
                }
            })
            .unwrap(),
        );
        let _other = core.run_in_thread(|| async { Ok(()) }).unwrap();
        debug.resume(Vec::new(), None);
        assert!(task.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending());

        debug.interrupt();
        let runner = std::thread::spawn(move || {
            assert!(task.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending());
            task
        });
        let stopped = debug.recv_stop_event_timeout(std::time::Duration::from_secs(1));
        let mut context = debug.read_registers();
        context.r0 = 123;
        debug.write_registers(&context);
        debug.resume(Vec::new(), Some(vec![2]));
        let _task = runner.join().unwrap();
        assert!(matches!(
            stopped,
            Ok(crate::engine::DebugStopReason::Signal(crate::engine::DebugSignal::Int, 1))
        ));
        assert_eq!(observed.load(Ordering::Relaxed), 1);
        assert_eq!(core.read_thread_context(1).unwrap().r0, 123);
    }

    async fn count_inline_svc(core: &mut ArmCore, calls: &mut Arc<AtomicU32>) -> Result<JumpTo> {
        calls.fetch_add(1, Ordering::Relaxed);
        Ok(JumpTo(core.read_pc_lr()?.0 | 1))
    }

    async fn call_nested_arm(core: &mut ArmCore, result: &mut Arc<AtomicU32>) -> Result<JumpTo> {
        let pc = core.read_pc_lr()?.0;
        let value = core.run_function(0x10001, &[0]).await?;
        result.store(value, Ordering::Relaxed);
        Ok(JumpTo(pc | 1))
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn stepping_svc_waits_for_nested_handlers_and_preserves_breakpoints() {
        extern crate std;

        use crate::engine::{DebugBreakpointKind, DebugStopReason};

        async fn call_nested_sync(core: &mut ArmCore, context: &mut (Arc<AtomicU32>, Arc<AtomicU32>)) -> Result<JumpTo> {
            let pc = core.read_pc_lr()?.0;
            let value = core.run_function_sync::<u32>(0x10001, &[0], |core, category| {
                assert_eq!(category, 2);
                context.1.fetch_add(1, Ordering::Relaxed);
                JumpTo(core.read_pc_lr()?.0 | 1).write(core, 0)
            })?;
            context.0.store(value, Ordering::Relaxed);
            Ok(JumpTo(pc | 1))
        }

        for (synchronous, breakpoint) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut core = ArmCore::new(Options::default()).unwrap();
            let engine = DebuggedArm32CpuEngine::new();
            let debug = engine.debug_inner();
            core.inner.lock().engine = Box::new(engine);
            crate::Allocator::init(&mut core).unwrap();
            let result = Arc::new(AtomicU32::new(0));
            let calls = Arc::new(AtomicU32::new(0));
            if synchronous {
                core.register_svc_handler(1, call_nested_sync, &(result.clone(), calls.clone())).unwrap();
            } else {
                core.register_svc_handler(1, call_nested_arm, &result).unwrap();
            }
            core.register_svc_handler(2, count_inline_svc, &calls).unwrap();
            core.load(&[0x01, 0xdf, 0x01, 0x30, 0x70, 0x47], 0x1000, 6).unwrap(); // svc #1; add r0, #1; bx lr
            core.load(&[0x02, 0xdf, 0x01, 0x30, 0x70, 0x47], 0x10000, 6).unwrap(); // svc #2; add r0, #1; bx lr
            if breakpoint {
                debug.add_breakpoint(0x10000, DebugBreakpointKind::Thumb16).unwrap();
            }
            let mut running = core.clone();
            let task = core
                .run_in_thread(move || async move { running.run_function::<()>(0x1001, &[0]).await })
                .unwrap();
            debug.resume(vec![1], None);
            let (tx, rx) = crossbeam::channel::bounded(1);
            let runner = std::thread::spawn(move || tx.send(futures::executor::block_on(task)).unwrap());
            let stopped = debug.recv_stop_event_timeout(std::time::Duration::from_secs(1));
            let context = debug.read_registers();
            let completed = (result.load(Ordering::Relaxed), calls.load(Ordering::Relaxed));
            let nested_stop = if breakpoint {
                debug.resume(vec![1], None);
                let stopped = debug.recv_stop_event_timeout(std::time::Duration::from_secs(1));
                Some((stopped, debug.read_registers(), calls.load(Ordering::Relaxed)))
            } else {
                None
            };
            debug.resume(Vec::new(), None);
            let finished = rx.recv_timeout(std::time::Duration::from_secs(1));
            debug.resume(Vec::new(), None);
            runner.join().unwrap();
            finished.unwrap().unwrap();

            if let Some((nested_stop, nested_context, nested_calls)) = nested_stop {
                assert!(matches!(stopped, Ok(DebugStopReason::SwBreak(1))));
                assert_eq!(context.pc, 0x10000);
                assert_eq!(completed, (0, 0));
                assert!(matches!(nested_stop, Ok(DebugStopReason::DoneStep(1))));
                assert_eq!(nested_context.pc, 0x10002);
                assert_eq!(nested_calls, 1);
            } else {
                assert!(matches!(stopped, Ok(DebugStopReason::DoneStep(1))));
                assert_eq!(context.pc, 0x1002);
                assert_eq!(context.r0, 0);
                assert_eq!(completed, (1, 1));
            }
            assert_eq!(result.load(Ordering::Relaxed), 1);
        }
    }

    #[test]
    fn yields_every_ten_thousand_instructions_across_svc() {
        let mut core = ArmCore::new(Options::default()).unwrap();
        Allocator::init(&mut core).unwrap();
        let _thread = core.run_in_thread(|| async { Ok(()) }).unwrap();
        let _context = core.enter_thread_context(1);
        let calls = Arc::new(AtomicU32::new(0));
        core.register_svc_handler(1, count_inline_svc, &calls).unwrap();
        let mut code = [0x01, 0x30, 0x01, 0xdf].repeat(10_000); // add r0, #1; svc #1
        code.extend_from_slice(&[0x70, 0x47]); // bx lr
        core.load(&code, 0x1000, code.len()).unwrap();

        let observer = core.clone();
        let mut run = pin!(core.run_function::<u32>(0x1001, &[0]));
        let mut cx = Context::from_waker(Waker::noop());
        for completed in [5_000, 10_000] {
            assert!(run.as_mut().poll(&mut cx).is_pending());
            assert_eq!(observer.read_param(0).unwrap(), completed);
            assert_eq!(calls.load(Ordering::Relaxed), completed - 1);
            assert_eq!(observer.save_context().cpsr & 0x3f, 0x3f);
        }
        assert!(matches!(run.as_mut().poll(&mut cx), Poll::Ready(Ok(10_000))));
        assert_eq!(calls.load(Ordering::Relaxed), 10_000);
    }

    #[test]
    fn nested_arm_calls_share_the_budget_and_keep_suspended_roots_visible() {
        let mut core = ArmCore::new(Options::default()).unwrap();
        Allocator::init(&mut core).unwrap();
        let _thread = core.run_in_thread(|| async { Ok(()) }).unwrap();
        let _context = core.enter_thread_context(1);
        let suspended = core.run_in_thread(|| async { Ok(()) }).unwrap();
        let mut suspended_context = core.read_thread_context(2).unwrap();
        suspended_context.r4 = 0x12345678;
        suspended_context.sp -= 4;
        write_generic(&mut core, suspended_context.sp, 0xabcdef01u32).unwrap();
        core.write_thread_context(2, &suspended_context);
        let result = Arc::new(AtomicU32::new(0));
        core.register_svc_handler(1, call_nested_arm, &result).unwrap();
        let mut outer = [0xc0, 0x46].repeat(5_000); // nop
        outer.extend_from_slice(&[0x01, 0xdf, 0x70, 0x47]); // svc #1; bx lr
        core.load(&outer, 0x1000, outer.len()).unwrap();
        let mut nested = [0x01, 0x30].repeat(5_000); // add r0, #1
        nested.extend_from_slice(&[0x70, 0x47]); // bx lr
        core.load(&nested, 0x10000, nested.len()).unwrap();

        let observer = core.clone();
        let mut run = pin!(core.run_function::<u32>(0x1001, &[17]));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(run.as_mut().poll(&mut cx).is_pending());
        assert_eq!(observer.read_param(0).unwrap(), 4_999);
        assert_eq!(result.load(Ordering::Relaxed), 0);
        let words = observer.stack_words().unwrap();
        assert!(words.contains(&17), "the caller's suspended R0 must remain visible");
        assert!(words.contains(&0x12345678));
        assert!(words.contains(&0xabcdef01));
        assert!(matches!(run.as_mut().poll(&mut cx), Poll::Ready(Ok(17))));
        assert_eq!(result.load(Ordering::Relaxed), 5_000);
        drop(suspended);
        let words = observer.stack_words().unwrap();
        assert!(!words.contains(&17));
        assert!(!words.contains(&0x12345678));
        assert!(!words.contains(&0xabcdef01));
    }

    #[test]
    fn failed_arm_calls_preserve_fault_registers_and_stack() {
        async fn throwing_handler(core: &mut ArmCore, _: &mut ()) -> Result<()> {
            core.write_return_value(&[99, 98])?;
            Err(WieError::FatalError("service failed".into()))
        }

        let mut core = ArmCore::new(Options::default()).unwrap();
        core.map(0x2000, 0x1000).unwrap();
        core.register_svc_handler(1, throwing_handler, &()).unwrap();
        let target = core.make_svc_stub(1, 0u32).unwrap();
        let mut context = core.save_context();
        context.r0 = 42;
        context.r1 = 43;
        context.sp = 0x3000;
        context.lr = 0x4001;
        let expected_sp = ((context.sp - size_of::<ArmCoreContext>() as u32) & !7) - 4;
        core.restore_context(&context);
        let result = futures::executor::block_on(core.run_function::<()>(target, &[1, 2, 3, 4, 5]));
        assert!(matches!(result, Err(WieError::FatalError(_))));
        let fault = core.save_context();
        assert_eq!((fault.r0, fault.r1), (99, 98));
        assert_eq!(fault.sp, expected_sp);

        core.restore_context(&context);
        let result = futures::executor::block_on(core.run_function::<()>(0x20001, &[1, 2, 3, 4, 5]));
        assert!(matches!(result, Err(WieError::InvalidMemoryAccess(0x20000))));
        let fault = core.save_context();
        assert_eq!((fault.r0, fault.r1), (1, 2));
        assert_eq!(fault.sp, expected_sp);
        assert_eq!(fault.pc, 0x20000);
        assert_eq!(fault.cpsr & 0x3f, 0x3f);
    }

    async fn ignore_guest_fault(core: &mut ArmCore, _: &mut ()) -> Result<()> {
        let _ = core.run_function::<()>(0x2001, &[]).await;
        write_generic(core, 0x3000, 2u32)
    }

    #[test]
    fn fault_ends_the_thread_even_if_its_caller_ignores_it() {
        let mut core = ArmCore::new(Options::default()).unwrap();
        Allocator::init(&mut core).unwrap();
        core.register_svc_handler(1, ignore_guest_fault, &()).unwrap();
        core.load(&[0x01, 0xdf, 0x70, 0x47], 0x1000, 4).unwrap(); // svc #1; bx lr
        core.load(&[0x2a, 0x20, 0x08, 0x68], 0x2000, 4).unwrap(); // movs r0, #42; ldr r0, [r1]
        core.load(&1u32.to_le_bytes(), 0x3000, 4).unwrap();
        let _waiting_thread = core.run_in_thread(|| async { Ok(()) }).unwrap();
        let mut thread_core = core.clone();
        let thread = core
            .run_in_thread(move || async move { thread_core.run_function::<()>(0x1001, &[0, 0x20000]).await })
            .unwrap();

        let result = futures::executor::block_on(thread);

        let Err(WieError::FatalError(message)) = result else {
            panic!("Expected the fault");
        };
        assert!(message.starts_with("Invalid memory access; address: 131072"), "{message}");
        assert_eq!(read_generic::<u32, _>(&core, 0x3000).unwrap(), 1);
        let state = core.inner.lock().fault_state.take().unwrap();
        assert_eq!(state.running_thread, Some(2));
        assert_eq!(state.threads.iter().map(|thread| thread.id).collect::<Vec<_>>(), [1, 2]);
        assert_eq!((state.threads[1].context.pc, state.threads[1].context.r1), (0x2002, 0x20000));
    }

    #[test]
    fn returning_arm_calls_do_not_reset_the_instruction_budget() {
        let mut core = ArmCore::new(Options::default()).unwrap();
        Allocator::init(&mut core).unwrap();
        let _thread = core.run_in_thread(|| async { Ok(()) }).unwrap();
        let _context = core.enter_thread_context(1);
        core.load(&[0x70, 0x47], 0x1000, 2).unwrap(); // bx lr
        let completed = Arc::new(AtomicU32::new(0));
        let observed = completed.clone();
        let mut run = pin!(async move {
            for _ in 0..10_001 {
                core.run_function::<()>(0x1001, &[]).await.unwrap();
                completed.fetch_add(1, Ordering::Relaxed);
            }
        });
        let mut cx = Context::from_waker(Waker::noop());
        assert!(run.as_mut().poll(&mut cx).is_pending());
        assert_eq!(observed.load(Ordering::Relaxed), 9_999);
        assert!(run.as_mut().poll(&mut cx).is_ready());
        assert_eq!(observed.load(Ordering::Relaxed), 10_001);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn ready_arm_threads_yield_and_allow_host_tasks_to_run() {
        use test_utils::{TestClock, TestPlatform};
        use wie_backend::{DefaultTaskRunner, System};

        let clock = TestClock::new();
        let system = System::new(Box::new(TestPlatform::with_clock(clock.clone())), "test", "test", DefaultTaskRunner);
        let mut core = ArmCore::new(Options::default()).unwrap();
        crate::Allocator::init(&mut core).unwrap();
        core.load(&[0x01, 0x30, 0xfd, 0xe7], 0x1000, 4).unwrap(); // add r0, #1; b 0x1000
        let polls = Arc::new(AtomicU32::new(0));
        for _ in 0..2 {
            let mut running = core.clone();
            let task = core
                .run_in_thread(move || async move { running.run_function::<()>(0x1001, &[0]).await })
                .unwrap();
            let clock = clock.clone();
            let polls = polls.clone();
            system.spawn(move || async move {
                let mut task = pin!(task);
                poll_fn(|cx| {
                    let result = task.as_mut().poll(cx);
                    assert!(result.is_pending());
                    polls.fetch_add(1, Ordering::Relaxed);
                    // Limit the executor to one step.
                    clock.advance(9);
                    result
                })
                .await
            });
        }
        let host_calls = Arc::new(AtomicU32::new(0));
        let observed = host_calls.clone();
        system.spawn(move || async move {
            host_calls.fetch_add(1, Ordering::Relaxed);
            Ok(())
        });

        system.tick().unwrap();
        assert_eq!(polls.load(Ordering::Relaxed), 2);
        assert_eq!(observed.load(Ordering::Relaxed), 1);
        let first = [1, 2].map(|thread| core.read_thread_context(thread).unwrap().r0);
        assert_eq!(first, [5_000, 5_000]);
        assert_eq!(core.inner.lock().instructions_remaining, 10_000);
        system.tick().unwrap();
        assert_eq!(polls.load(Ordering::Relaxed), 4);
        for (thread, previous) in [1, 2].into_iter().zip(first) {
            assert_eq!(core.read_thread_context(thread).unwrap().r0 - previous, 5_000);
        }
    }

    #[test]
    fn double_result_reaches_guest_registers_in_low_high_word_order() {
        async fn return_double(_core: &mut ArmCore, value: &mut f64) -> Result<f64> {
            Ok(*value)
        }

        let mut core = ArmCore::new(Options::default()).unwrap();
        // push {r4, lr}; mov r4, r3; blx r2; stmia r4, {r0, r1}; pop {r4, pc}
        let code = [0xe92d4010u32, 0xe1a04003, 0xe12fff32, 0xe8840003, 0xe8bd8010];
        core.load(cast_slice(&code), 0x1000, 0x1000).unwrap();
        let mut context = core.save_context();
        context.sp = 0x2000;
        core.restore_context(&context);
        core.register_svc_handler(1, return_double, &-1.1).unwrap();
        let function = core.make_svc_stub(1, 0u32).unwrap();
        futures::executor::block_on(core.run_function::<()>(0x1000, &[0, 0, function, 0x1800])).unwrap();
        assert_eq!(read_generic::<u32, _>(&core, 0x1800).unwrap(), 0x9999999a);
        assert_eq!(read_generic::<u32, _>(&core, 0x1804).unwrap(), 0xbff19999);
    }
}
