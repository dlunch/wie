use core::mem::{offset_of, size_of};

use bytemuck::Zeroable;
use wipi_types::ktf::mn::context::MnThreadContext;

use wie_core_arm::{Allocator, AlternateStack, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::runtime::{
    image::IMAGE_BASE,
    java::jvm_support::{KtfJvmSupportContext, SUPPORT_CONTEXT_BASE},
};

pub const MN_NATIVE_STACK_SIZE: u32 = 0x10000;

pub fn allocate_thread_context(core: &mut ArmCore) -> Result<(u32, u32, AlternateStack)> {
    let stack = core.allocate_alternate_stack(MN_NATIVE_STACK_SIZE)?;
    let size = size_of::<MnThreadContext>() as u32;
    let ptr = Allocator::alloc(core, size)?;
    write_generic(
        core,
        ptr,
        MnThreadContext {
            native_sp: stack.top(),
            class_base: IMAGE_BASE,
            ..MnThreadContext::zeroed()
        },
    )?;
    let mut registers = core.save_context();
    registers.fp = ptr;
    core.restore_context(&registers);
    Ok((ptr, size, stack))
}

pub fn set_current_mn_thread_context(core: &mut ArmCore, ptr_thread_context: u32) -> Result<()> {
    let support: KtfJvmSupportContext = read_generic(core, SUPPORT_CONTEXT_BASE)?;
    if support.ptr_mn_thread_context_slot != 0 {
        write_generic(core, support.ptr_mn_thread_context_slot, ptr_thread_context)?;
    }
    write_generic(
        core,
        SUPPORT_CONTEXT_BASE + offset_of!(KtfJvmSupportContext, ptr_mn_thread_context) as u32,
        ptr_thread_context,
    )
}

pub fn set_mn_thread_context_slot(core: &mut ArmCore, ptr_slot: u32) -> Result<()> {
    let ptr_context = current_mn_thread_context(core)?;
    write_generic(core, ptr_slot, ptr_context)?;
    write_generic(
        core,
        SUPPORT_CONTEXT_BASE + offset_of!(KtfJvmSupportContext, ptr_mn_thread_context_slot) as u32,
        ptr_slot,
    )
}

pub fn current_mn_thread_context(core: &ArmCore) -> Result<u32> {
    read_generic(
        core,
        SUPPORT_CONTEXT_BASE + offset_of!(KtfJvmSupportContext, ptr_mn_thread_context) as u32,
    )
}
