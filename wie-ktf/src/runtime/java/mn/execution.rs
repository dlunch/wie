use alloc::{boxed::Box, vec};
use core::mem::offset_of;

use jvm::{ClassInstance, Jvm};
use wipi_types::ktf::mn::{
    MnImageDescriptor,
    context::{MnExceptionFrame, MnExceptionFrameHeader, MnThreadContext},
};

use wie_core_arm::ArmCore;
use wie_util::{Result, WieError, read_generic, write_generic};

use crate::runtime::{
    image::IMAGE_BASE,
    java::jvm_support::{JavaMethod, JavaMethodResult, JavaMethodRunResult, KtfJvmSupport},
    with_arm_context,
};

use super::{
    read_symbol,
    thread_context::{MN_NATIVE_STACK_SIZE, current_mn_thread_context},
};

pub async fn run_mn_with_unwind(core: &mut ArmCore, pc: u32, args: &[u32]) -> Result<JavaMethodRunResult> {
    let caller_context = core.save_context();
    let ptr_mn_context = current_mn_thread_context(core)?;
    let saved: MnThreadContext = read_generic(core, ptr_mn_context)?;
    let mut context = saved;
    // The JVM propagates exceptions across this call boundary. Guest catches
    // in the enclosing invocation become active again when the call returns.
    context.ptr_exception_handler = 0;
    // Resolver helpers may save Java SP on the native stack instead of in the
    // thread record. Keep the active stack and give reentrant helpers their own.
    let _native_stack = if (saved.native_sp - MN_NATIVE_STACK_SIZE..=saved.native_sp).contains(&caller_context.sp) {
        let stack = core.allocate_alternate_stack(MN_NATIVE_STACK_SIZE)?;
        context.native_sp = stack.top();
        Some(stack)
    } else {
        None
    };
    write_generic(core, ptr_mn_context, context)?;
    let result = core.run_function(pc, args).await.map_err(|error| with_arm_context(core, error));
    core.restore_context(&caller_context);
    write_generic(core, ptr_mn_context, saved)?;
    result
}

pub fn handle_mn_exception(core: &mut ArmCore, jvm: &Jvm, exception: Box<dyn ClassInstance>) -> Result<JavaMethodResult> {
    let ptr_context = current_mn_thread_context(core)?;
    let ptr_exception = KtfJvmSupport::class_instance_raw(&exception);
    let mut context: MnThreadContext = read_generic(core, ptr_context)?;
    let ptr_symbols: u32 = read_generic(core, IMAGE_BASE + offset_of!(MnImageDescriptor, ptr_symbols) as u32)?;
    let mut ptr_frame = context.ptr_exception_handler;
    while ptr_frame != 0 {
        let header: MnExceptionFrameHeader = read_generic(core, ptr_frame)?;
        let entries = JavaMethod::from_raw(header.ptr_method, core).exception_table()?;
        if !entries.is_empty() {
            let frame: MnExceptionFrame = read_generic(core, ptr_frame)?;
            for entry in entries {
                if !(entry.from_pc..entry.to_pc).contains(&frame.current_pc) {
                    continue;
                }
                let matches = if entry.ptr_class & 1 == 0 {
                    JavaMethod::exception_class_matches(core, jvm, &*exception, entry.ptr_class)?
                } else {
                    jvm.is_instance(&*exception, &read_symbol(core, ptr_symbols, entry.ptr_class)?)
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
