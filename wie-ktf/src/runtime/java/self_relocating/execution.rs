use alloc::{sync::Arc, vec, vec::Vec};
use core::mem::offset_of;

use jvm::{ClassInstance, Jvm};
use wipi_types::ktf::java::JavaExceptionHandler as RawJavaExceptionHandler;

use wie_core_arm::ArmCore;
use wie_util::{Result, WieError, read_generic, write_generic};

use crate::runtime::{
    java::jvm_support::{JavaMethod, JavaMethodResult, JavaMethodRunResult, KtfJvmSupport},
    with_arm_context,
};

use super::thread_context::{current_java_exception_handler, set_current_java_exception_handler};

// Re-enters `run_function` if a Java catch handler matches the current ARM frame —
// mirrors the trampoline path in `interface.rs::map_jump_result`, but for the
// outermost frame whose caller is the Rust JVM rather than another ARM trampoline.
pub async fn run_self_relocating_with_unwind(core: &mut ArmCore, mut pc: u32, mut args: Vec<u32>) -> Result<JavaMethodRunResult> {
    let caller_context = core.save_context();
    // Handler records belong to the frames of one call from the host: the call starts without any, and the caller's are
    // put back when it ends, which also drops the records of frames that an exception left without unlinking.
    let caller_exception_handler = current_java_exception_handler(core)?;
    set_current_java_exception_handler(core, 0)?;
    let result = loop {
        match core.run_function::<JavaMethodRunResult>(pc, &args).await {
            Ok(r) => break Ok(r),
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
                break Err(error);
            }
        }
    };
    set_current_java_exception_handler(core, caller_exception_handler)?;

    result
}

pub fn handle_self_relocating_exception(core: &mut ArmCore, jvm: &Jvm, exception: Arc<dyn ClassInstance>) -> Result<JavaMethodResult> {
    let mut ptr_handler = current_java_exception_handler(core)?;

    // Every frame links a record to that of its caller.
    while ptr_handler != 0 {
        let ptr_method = read_generic(core, ptr_handler)?;
        let exception_table = JavaMethod::from_raw(ptr_method, core).exception_table()?;
        // A method without catches links only the record header, so the rest is read only for a method that has them.
        if !exception_table.is_empty() {
            let exception_handler: RawJavaExceptionHandler = read_generic(core, ptr_handler)?;

            for entry in exception_table {
                if entry.from_pc <= exception_handler.current_pc
                    && exception_handler.current_pc < entry.to_pc
                    && JavaMethod::exception_class_matches(core, jvm, &*exception, entry.ptr_class)?
                {
                    // The guest catch block reads the thrown object from this frame slot.
                    write_generic(
                        core,
                        ptr_handler + offset_of!(RawJavaExceptionHandler, ptr_exception_class_instance) as u32,
                        KtfJvmSupport::class_instance_raw(&exception),
                    )?;
                    // The handler runs outside the range that led to it, so a `finally` that rethrows must not catch its own throw.
                    write_generic(core, ptr_handler + offset_of!(RawJavaExceptionHandler, current_pc) as u32, entry.target)?;
                    // The frames called by the catching one are abandoned without unlinking their records.
                    set_current_java_exception_handler(core, ptr_handler)?;
                    let restore_context: u32 = read_generic(core, exception_handler.ptr_functions + 4)?;
                    let contexts_base = ptr_handler + 24;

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
        }

        ptr_handler = read_generic(core, ptr_handler + offset_of!(RawJavaExceptionHandler, ptr_old_handler) as u32)?;
    }

    Err(WieError::JavaException(KtfJvmSupport::class_instance_raw(&exception)))
}
