use alloc::{boxed::Box, vec, vec::Vec};
use core::mem::offset_of;

use jvm::{ClassInstance, Jvm};
use wipi_types::ktf::java::JavaExceptionHandler as RawJavaExceptionHandler;

use wie_core_arm::ArmCore;
use wie_util::{Result, WieError, read_generic, write_generic};

use crate::runtime::{
    java::jvm_support::{JavaMethod, JavaMethodResult, JavaMethodRunResult, KtfJvmSupport},
    with_arm_context,
};

use super::thread_context::current_java_exception_handler;

// Re-enters `run_function` if a Java catch handler matches the current ARM frame —
// mirrors the trampoline path in `interface.rs::map_jump_result`, but for the
// outermost frame whose caller is the Rust JVM rather than another ARM trampoline.
pub async fn run_self_relocating_with_unwind(core: &mut ArmCore, mut pc: u32, mut args: Vec<u32>) -> Result<JavaMethodRunResult> {
    let caller_context = core.save_context();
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

pub fn handle_self_relocating_exception(core: &mut ArmCore, jvm: &Jvm, exception: Box<dyn ClassInstance>) -> Result<JavaMethodResult> {
    let current_java_exception_handler = current_java_exception_handler(core)?;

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
            && JavaMethod::exception_class_matches(core, jvm, &*exception, entry.ptr_class)?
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
