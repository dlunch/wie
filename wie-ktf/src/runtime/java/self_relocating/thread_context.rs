use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::runtime::java::jvm_support::{JavaMethodRunResult, KtfJvmSupportContext, SUPPORT_CONTEXT_BASE};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct KtfJvmThreadContext {
    unk: [u32; 7],
    stack_limit: u32,
    current_java_exception_handler: u32,
    /// Set nonzero by a native method body that stores its result in `native_result` instead of r0; 2 for an `int`.
    native_result_type: u32,
    native_result: u32,
}

pub fn allocate_thread_context(core: &mut ArmCore) -> Result<(u32, u32)> {
    let size = size_of::<KtfJvmThreadContext>() as u32;
    let ptr = Allocator::alloc(core, size)?;
    write_generic(core, ptr, KtfJvmThreadContext::zeroed())?;
    Ok((ptr, size))
}

pub fn set_current_thread_context(core: &mut ArmCore, ptr_thread_context: u32) -> Result<()> {
    write_generic(
        core,
        SUPPORT_CONTEXT_BASE + offset_of!(KtfJvmSupportContext, ptr_current_jvm_thread_context) as u32,
        ptr_thread_context,
    )
}

pub fn current_thread_context(core: &ArmCore) -> Result<u32> {
    let context_data: KtfJvmSupportContext = read_generic(core, SUPPORT_CONTEXT_BASE)?;

    Ok(context_data.ptr_current_jvm_thread_context)
}

pub fn current_java_exception_handler(core: &mut ArmCore) -> Result<u32> {
    let ptr_thread_context = current_thread_context(core)?;
    let thread_context: KtfJvmThreadContext = read_generic(core, ptr_thread_context)?;

    Ok(thread_context.current_java_exception_handler)
}

pub fn set_current_java_exception_handler(core: &mut ArmCore, ptr_handler: u32) -> Result<()> {
    let ptr_thread_context = current_thread_context(core)?;

    write_generic(
        core,
        ptr_thread_context + offset_of!(KtfJvmThreadContext, current_java_exception_handler) as u32,
        ptr_handler,
    )
}

/// Replaces the r0 result of a native method body with the result it stored in the thread context, if any.
pub fn take_native_result(core: &mut ArmCore, result: JavaMethodRunResult) -> Result<JavaMethodRunResult> {
    let ptr_thread_context = current_thread_context(core)?;
    let thread_context: KtfJvmThreadContext = read_generic(core, ptr_thread_context)?;
    if thread_context.native_result_type == 0 {
        return Ok(result);
    }

    // Cleared so that an enclosing body returning in r0 does not report the result of a native call it made.
    write_generic(
        core,
        ptr_thread_context + offset_of!(KtfJvmThreadContext, native_result_type) as u32,
        0u32,
    )?;

    Ok(JavaMethodRunResult {
        result: thread_context.native_result,
        ..result
    })
}
