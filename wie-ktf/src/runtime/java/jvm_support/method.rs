use alloc::{borrow::Cow, boxed::Box, string::String, vec, vec::Vec};
use core::{
    fmt::{self, Debug, Formatter},
    mem::{offset_of, size_of},
    ops::{Deref, DerefMut},
};
use jvm::{ClassInstance, JavaError, JavaValue, Jvm, Method, Result as JvmResult};
use jvm_class_proto::JavaMethodProto;
use jvm_types::{JavaType, MethodAccessFlags};
use wipi_types::ktf::{
    java::{
        JavaExceptionHandler as RawJavaExceptionHandler, JavaMethodDefinition as RawJavaMethod,
        JavaMethodExceptionTableEntry as RawJavaMethodExceptionTableEntry,
    },
    mn::{
        MnImageDescriptor,
        context::{MnExceptionFrame, MnExceptionFrameHeader, MnThreadContext},
    },
};

use alloc::sync::Arc;
use wie_core_arm::{
    Allocator, ArmCore, EmulatedFunction, EmulatedFunctionParam, RUN_FUNCTION_LR, RegisteredFunction, RegisteredFunctionHolder, ResultWriter, SvcId,
};
use wie_jvm_support::native::{NativeJavaValueCodec, decode_method_arguments, encode_method_arguments, method_argument_word_count};
use wie_util::{ByteWrite, Result, WieError, read_generic, read_null_terminated_string_bytes, write_generic};

use crate::{
    emulator::IMAGE_BASE,
    runtime::{SVC_CATEGORY_JAVA, java::JavaSvcFunctions, java::jvm_support::JavaClassDefinition, with_arm_context},
};

use super::{
    KtfJvmSupport, KtfJvmSupportContext, MN_NATIVE_STACK_SIZE, SUPPORT_CONTEXT_BASE, class_instance::JavaClassInstance, name::JavaFullName,
    value::JavaValueCodec,
};

pub struct JavaMethod {
    pub ptr_raw: u32,
    core: ArmCore,
}

impl JavaMethod {
    pub fn from_raw(ptr_raw: u32, core: &ArmCore) -> Self {
        Self { ptr_raw, core: core.clone() }
    }

    pub fn new<C, Context>(
        core: &mut ArmCore,
        jvm: &Jvm,
        ptr_class: u32,
        class_name: &str,
        proto: JavaMethodProto<C>,
        context: Context,
        java_functions: JavaSvcFunctions,
    ) -> Result<Self>
    where
        C: ?Sized + 'static + Send,
        Context: Deref<Target = C> + DerefMut + Clone + 'static + Sync + Send,
    {
        let full_name = JavaFullName::new(0, &proto.name, &proto.descriptor);
        let full_name_bytes = full_name.as_bytes();

        let ptr_name = Allocator::alloc(core, full_name_bytes.len() as u32)?;
        core.write_bytes(ptr_name, &full_name_bytes)?;

        let ptr_raw = Allocator::alloc(core, size_of::<RawJavaMethod>() as u32)?;

        let access_flags = proto.access_flags;
        let (fn_body, fn_body_native) = Self::register_java_method(core, jvm, ptr_raw, class_name, proto, context, java_functions)?;

        write_generic(
            core,
            ptr_raw,
            RawJavaMethod {
                fn_body,
                ptr_class,
                fn_body_native_or_exception_table: fn_body_native,
                ptr_name,
                exception_table_count: 0,
                frame_size: 0,
                index_in_vtable: 0, // to be filled later
                access_flags: access_flags.bits(),
                unk6: 0,
            },
        )?;

        tracing::trace!("Wrote method {} at {ptr_raw:#x}", full_name.name());

        Ok(Self::from_raw(ptr_raw, core))
    }

    pub fn write_vtable_index(&mut self, new_index: u16) -> Result<()> {
        let mut raw: RawJavaMethod = read_generic(&self.core, self.ptr_raw)?;

        raw.index_in_vtable = new_index;

        write_generic(&mut self.core, self.ptr_raw, raw)?;

        Ok(())
    }

    pub fn ptr_class(&self) -> u32 {
        let raw: RawJavaMethod = read_generic(&self.core, self.ptr_raw).unwrap();

        raw.ptr_class
    }

    pub fn name(&self) -> Result<JavaFullName> {
        let raw: RawJavaMethod = read_generic(&self.core, self.ptr_raw)?;

        JavaFullName::from_ptr(&self.core, raw.ptr_name)
    }

    pub async fn run(&self, args: Box<[JavaValue]>) -> Result<JavaValue> {
        let raw: RawJavaMethod = read_generic(&self.core, self.ptr_raw)?;
        let return_type = JavaType::parse(&self.descriptor()).as_method().1.clone();

        let mut core = self.core.clone();

        let codec = JavaValueCodec::new(&self.core);
        let raw_args = encode_method_arguments(&codec, &args);

        let access_flags = MethodAccessFlags::from_bits_truncate(raw.access_flags);

        // Re-enters `run_function` if a Java catch handler matches the current ARM frame —
        // mirrors the trampoline path in `interface.rs::map_jump_result`, but for the
        // outermost frame whose caller is the Rust JVM rather than another ARM trampoline.
        async fn run_with_unwind(core: &mut ArmCore, mut pc: u32, mut args: Vec<u32>) -> Result<JavaMethodRunResult> {
            let caller_context = core.save_context();
            let ptr_mn_context = KtfJvmSupport::current_mn_thread_context(core)?;
            if ptr_mn_context != 0 {
                let saved: MnThreadContext = read_generic(core, ptr_mn_context)?;
                let mut context = saved;
                // The JVM propagates exceptions across this call boundary. Guest catches
                // in the enclosing invocation become active again when the call returns.
                context.ptr_exception_handler = 0;
                // Resolver helpers may save Java SP on the native stack instead of in the
                // thread record. Keep the active stack and give reentrant helpers their own.
                let native_stack = if (saved.native_sp - MN_NATIVE_STACK_SIZE..=saved.native_sp).contains(&caller_context.sp) {
                    let ptr_stack = Allocator::alloc(core, MN_NATIVE_STACK_SIZE)?;
                    context.native_sp = (ptr_stack + MN_NATIVE_STACK_SIZE) & !7;
                    Some(ptr_stack)
                } else {
                    None
                };
                write_generic(core, ptr_mn_context, context)?;
                let result = core.run_function(pc, &args).await.map_err(|error| with_arm_context(core, error));
                core.restore_context(&caller_context);
                write_generic(core, ptr_mn_context, saved)?;
                if let Some(ptr_stack) = native_stack {
                    Allocator::free(core, ptr_stack, MN_NATIVE_STACK_SIZE)?;
                }
                return result;
            }
            loop {
                match core.run_function::<JavaMethodRunResult>(pc, &args).await {
                    Ok(r) => return Ok(r),
                    Err(WieError::JavaExceptionUnwind {
                        context_base,
                        target,
                        next_pc,
                    }) => {
                        tracing::debug!("Resuming via exception restore: pc={next_pc:#x}, context_base={context_base:#x}, target={target:#x}");
                        core.restore_context(&caller_context);
                        pc = next_pc;
                        args = vec![context_base, target];
                    }
                    Err(e) => {
                        let error = match e {
                            error @ WieError::JavaException(_) => {
                                core.restore_context(&caller_context);
                                error
                            }
                            error => with_arm_context(core, error),
                        };
                        return Err(error);
                    }
                }
            }
        }

        let result: JavaMethodRunResult = if access_flags.contains(MethodAccessFlags::NATIVE) {
            let arg_container = Allocator::alloc(&mut core, (raw_args.len() as u32) * 4)?;
            for (i, arg) in raw_args.iter().enumerate() {
                write_generic(&mut core, arg_container + (i * 4) as u32, *arg)?;
            }

            tracing::trace!("Calling native method: {:#x}", raw.fn_body_native_or_exception_table);
            let result = run_with_unwind(&mut core, raw.fn_body_native_or_exception_table, vec![arg_container]).await;

            Allocator::free(&mut core, arg_container, (raw_args.len() as u32) * 4)?;

            KtfJvmSupport::take_native_result(&mut core, result?)?
        } else {
            let mut params = vec![0];
            params.extend(raw_args);

            tracing::trace!("Calling method: {:#x}", raw.fn_body);
            run_with_unwind(&mut core, raw.fn_body, params).await?
        };

        if matches!(return_type, JavaType::Double | JavaType::Long) {
            Ok(codec.decode_wide(result.result, result.result_high, &return_type))
        } else {
            Ok(codec.decode_word(result.result, &return_type))
        }
    }

    fn exception_table(&self) -> Result<Vec<RawJavaMethodExceptionTableEntry>> {
        let raw: RawJavaMethod = read_generic(&self.core, self.ptr_raw)?;

        let mut result = Vec::with_capacity(raw.exception_table_count as _);

        if raw.exception_table_count == 0 {
            return Ok(result);
        }

        let mut cursor = raw.fn_body_native_or_exception_table;
        for _ in 0..raw.exception_table_count {
            let address = read_generic(&self.core, cursor)?;
            cursor += 4;

            result.push(read_generic(&self.core, address)?);
        }

        Ok(result)
    }

    pub(super) fn exception_class_matches(core: &ArmCore, jvm: &Jvm, exception: &dyn ClassInstance, ptr_class: u32) -> Result<bool> {
        if ptr_class == 0 {
            return Ok(true);
        }

        if let Some(instance) = exception.as_any().downcast_ref::<JavaClassInstance>() {
            for class in instance.class()?.read_class_hierarchy()? {
                if class.ptr_raw == ptr_class || class.ptr_vtable()? == ptr_class {
                    return Ok(true);
                }
            }

            return Ok(false);
        }

        let class = JavaClassDefinition::from_raw(ptr_class, core);
        Ok(jvm.is_instance(exception, &class.name()?))
    }

    pub async fn handle_exception(core: &mut ArmCore, jvm: &Jvm, exception: Box<dyn ClassInstance>) -> Result<JavaMethodResult> {
        tracing::warn!("Java exception thrown: {exception:?}");

        let ptr_mn_context = KtfJvmSupport::current_mn_thread_context(core)?;
        if ptr_mn_context != 0 {
            let ptr_exception = KtfJvmSupport::class_instance_raw(&exception);
            return Self::handle_mn_exception(core, jvm, &*exception, ptr_exception, ptr_mn_context);
        }

        let current_java_exception_handler = KtfJvmSupport::current_java_exception_handler(core)?;

        if current_java_exception_handler == 0 {
            return Err(WieError::JavaException(KtfJvmSupport::class_instance_raw(&exception)));
        }

        let ptr_method = read_generic(core, current_java_exception_handler)?;
        let method = JavaMethod::from_raw(ptr_method, core);
        let exception_table = method.exception_table()?;
        if exception_table.is_empty() {
            return Err(WieError::JavaException(KtfJvmSupport::class_instance_raw(&exception)));
        }
        let exception_handler: RawJavaExceptionHandler = read_generic(core, current_java_exception_handler)?;

        for entry in exception_table {
            if entry.from_pc <= exception_handler.current_pc
                && exception_handler.current_pc < entry.to_pc
                && Self::exception_class_matches(core, jvm, &*exception, entry.ptr_class)?
            {
                // The guest catch block reads the thrown object from this frame slot.
                write_generic(
                    core,
                    current_java_exception_handler + offset_of!(RawJavaExceptionHandler, ptr_exception_class_instance) as u32,
                    KtfJvmSupport::class_instance_raw(&exception),
                )?;
                let restore_context: u32 = read_generic(core, exception_handler.ptr_functions + 4)?;
                let contexts_base = current_java_exception_handler + 24;

                tracing::debug!(
                    "Java exception handler found: {:#x}, method: {:#x}",
                    entry.target,
                    exception_handler.ptr_method
                );

                return Err(WieError::JavaExceptionUnwind {
                    context_base: contexts_base,
                    target: entry.target,
                    next_pc: restore_context,
                });
            }
        }

        Err(WieError::JavaException(KtfJvmSupport::class_instance_raw(&exception)))
    }

    fn handle_mn_exception(
        core: &mut ArmCore,
        jvm: &Jvm,
        exception: &dyn ClassInstance,
        ptr_exception: u32,
        ptr_context: u32,
    ) -> Result<JavaMethodResult> {
        let mut context: MnThreadContext = read_generic(core, ptr_context)?;
        let ptr_symbols: u32 = read_generic(core, IMAGE_BASE + offset_of!(MnImageDescriptor, ptr_symbols) as u32)?;
        let mut ptr_frame = context.ptr_exception_handler;
        while ptr_frame != 0 {
            let header: MnExceptionFrameHeader = read_generic(core, ptr_frame)?;
            let entries = Self::from_raw(header.ptr_method, core).exception_table()?;
            if !entries.is_empty() {
                let frame: MnExceptionFrame = read_generic(core, ptr_frame)?;
                for entry in entries {
                    if !(entry.from_pc..entry.to_pc).contains(&frame.current_pc) {
                        continue;
                    }
                    let matches = if entry.ptr_class & 1 == 0 {
                        Self::exception_class_matches(core, jvm, exception, entry.ptr_class)?
                    } else {
                        let ptr_name = read_generic(core, ptr_symbols + (entry.ptr_class >> 1) * size_of::<u32>() as u32)?;
                        let name = read_null_terminated_string_bytes(core, ptr_name)?;
                        jvm.is_instance(exception, &String::from_utf8_lossy(&name))
                    };
                    if !matches {
                        continue;
                    }

                    write_generic(core, ptr_frame + offset_of!(MnExceptionFrame, ptr_exception) as u32, ptr_exception)?;
                    context.ptr_exception_handler = ptr_frame;
                    context.exception_state = frame.exception_state;
                    write_generic(core, ptr_context, context)?;

                    let mut registers = core.save_context();
                    registers.r4 = frame.r4;
                    registers.r5 = frame.r5;
                    registers.r6 = frame.r6;
                    registers.r7 = frame.r7;
                    registers.r8 = frame.r8;
                    registers.sb = frame.r9;
                    registers.sl = frame.r10;
                    registers.sp = frame.sp;
                    core.restore_context(&registers);
                    tracing::debug!("MN exception handler {:#x}, target {}", frame.return_pc, entry.target);
                    return Ok(JavaMethodResult::new(vec![entry.target], Some(frame.return_pc)));
                }
            }
            ptr_frame = header.ptr_previous;
        }

        Err(WieError::JavaException(ptr_exception))
    }

    fn register_java_method<C, Context>(
        core: &mut ArmCore,
        jvm: &Jvm,
        ptr_method: u32,
        class_name: &str,
        proto: JavaMethodProto<C>,
        context: Context,
        java_functions: JavaSvcFunctions,
    ) -> Result<(u32, u32)>
    where
        C: ?Sized + 'static + Send,
        Context: Deref<Target = C> + DerefMut + Clone + 'static + Sync + Send,
    {
        let java_type = JavaType::parse(&proto.descriptor);
        let (parameter_types, return_type) = java_type.as_method();

        let mut parameter_types = parameter_types.to_vec();
        if !proto.access_flags.contains(MethodAccessFlags::STATIC) {
            parameter_types.insert(0, JavaType::Class(class_name.into()));
        }

        let proxy = JavaMethodProxy {
            ptr_method,
            jvm: jvm.clone(),
            proto,
            context,
            parameter_types,
            return_type: return_type.clone(),
        };

        let proxy = Arc::new(Box::new(RegisteredFunctionHolder::new(proxy, &())) as Box<dyn RegisteredFunction>);
        java_functions.lock().insert(ptr_method, proxy.clone());

        // Entry-field addresses identify the ABI while sharing the method implementation.
        let fn_body = core.make_svc_stub(SVC_CATEGORY_JAVA, ptr_method)?;
        // AOT code selects the ABI using the original handset implementation,
        // which need not have the same native flag as our host prototype.
        // Host methods have no guest exception table, so both entries can coexist.
        let ptr_native_entry = ptr_method + offset_of!(RawJavaMethod, fn_body_native_or_exception_table) as u32;
        java_functions.lock().insert(ptr_native_entry, proxy);
        let fn_native = core.make_svc_stub(SVC_CATEGORY_JAVA, ptr_native_entry)?;

        Ok((fn_body, fn_native))
    }
}

#[async_trait::async_trait]
impl Method for JavaMethod {
    fn name(&self) -> Cow<'_, str> {
        let name = self.name().unwrap();

        Cow::Owned(name.name().into())
    }

    fn descriptor(&self) -> Cow<'_, str> {
        let name = self.name().unwrap();

        Cow::Owned(name.descriptor().into())
    }

    async fn run(&self, jvm: &Jvm, args: Box<[JavaValue]>) -> JvmResult<JavaValue> {
        match self.run(args).await {
            Ok(value) => Ok(value),
            Err(error) => Err(KtfJvmSupport::to_java_err(jvm, &self.core, error).await),
        }
    }

    fn access_flags(&self) -> MethodAccessFlags {
        let raw: RawJavaMethod = read_generic(&self.core, self.ptr_raw).unwrap();

        MethodAccessFlags::from_bits_truncate(raw.access_flags)
    }
}

impl Debug for JavaMethod {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("JavaMethod").field("ptr_raw", &self.ptr_raw).finish()
    }
}

struct JavaMethodProxy<C, Context>
where
    C: ?Sized + Send,
    Context: Deref<Target = C> + DerefMut + Clone,
{
    ptr_method: u32,
    jvm: Jvm,
    proto: JavaMethodProto<C>,
    context: Context,
    parameter_types: Vec<JavaType>,
    return_type: JavaType,
}

#[async_trait::async_trait]
impl<C, Context> EmulatedFunction<(), JavaMethodResult, ()> for JavaMethodProxy<C, Context>
where
    C: ?Sized + Send,
    Context: Deref<Target = C> + DerefMut + Clone + 'static + Sync + Send,
{
    async fn call(&self, core: &mut ArmCore, _: &mut ()) -> Result<JavaMethodResult> {
        let param_count = method_argument_word_count(&self.parameter_types);

        let native_entry = self.ptr_method + offset_of!(RawJavaMethod, fn_body_native_or_exception_table) as u32;
        let raw_args = if SvcId::get(core, 0).0 == native_entry {
            let param_base = u32::get(core, 0);
            (0..param_count)
                .map(|x| read_generic(core, param_base + (x as u32) * 4))
                .collect::<wie_util::Result<Vec<u32>>>()?
        } else {
            (0..param_count).map(|x| u32::get(core, x + 1)).collect::<Vec<_>>()
        };

        let codec = JavaValueCodec::new(core);
        let args = decode_method_arguments(&codec, &self.parameter_types, &raw_args);
        let support: KtfJvmSupportContext = read_generic(core, SUPPORT_CONTEXT_BASE)?;
        let _frame = (support.ptr_visit_gc_root != 0).then(|| self.jvm.push_native_frame(&args));

        let mut context = self.context.clone();
        let (_, lr) = core.read_pc_lr()?;

        let result = self.proto.body.call(&self.jvm, &mut context, args.into_boxed_slice()).await;
        if let Err(JavaError::JavaException(x)) = result {
            // if we executed this from rust code, we should propagate this down
            if lr == RUN_FUNCTION_LR {
                let java_exception = KtfJvmSupport::class_instance_raw(&x);
                return Err(WieError::JavaException(java_exception));
            }
            return JavaMethod::handle_exception(core, &self.jvm, x).await;
        }

        let result = if matches!(self.return_type, JavaType::Double | JavaType::Long) {
            let (result, result_high) = codec.encode_wide(&result.unwrap());
            vec![result, result_high]
        } else {
            vec![codec.encode_word(&result.unwrap())]
        };

        Ok(JavaMethodResult { result, next_pc: None })
    }
}

pub struct JavaMethodResult {
    result: Vec<u32>,
    next_pc: Option<u32>,
}

impl JavaMethodResult {
    pub fn new(result: Vec<u32>, next_pc: Option<u32>) -> Self {
        Self { result, next_pc }
    }
}

impl ResultWriter<JavaMethodResult> for JavaMethodResult {
    fn write(self, core: &mut ArmCore, next_pc: u32) -> Result<()> {
        core.write_return_value(&self.result)?;

        if let Some(x) = self.next_pc {
            core.set_next_pc(x)?;
        } else {
            core.set_next_pc(next_pc)?;
        }

        Ok(())
    }
}

pub struct JavaMethodRunResult {
    pub result: u32,
    pub result_high: u32,
}

impl wie_core_arm::RunFunctionResult<JavaMethodRunResult> for JavaMethodRunResult {
    fn get(core: &ArmCore) -> Self {
        let result = core.read_param(0).unwrap();
        let result_high = core.read_param(1).unwrap();

        Self { result, result_high }
    }
}
