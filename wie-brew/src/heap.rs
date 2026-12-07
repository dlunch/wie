use core::mem::{offset_of, size_of};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, WieError, read_generic};

use crate::{
    Context, Method, Object, allocate,
    helpers::{self, Allocation},
    shell::Shell,
};

pub const METHODS: &[Method] = methods![add_ref, release, malloc, realloc, free, str_dup, check_avail, get_mem_stats];

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(core, Object { vt, refs: 1 })
}

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IHEAP_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IHEAP_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<Object>() as u32)?;
    }
    Ok(refs)
}

async fn malloc(core: &mut ArmCore, ctx: &mut Context, this: u32, size: u32) -> Result<u32> {
    tracing::debug!("IHEAP_Malloc({this:#x}, {size:#x})");
    helpers::malloc(core, ctx.shell, size)
}

stub!(realloc, "IHEAP_Realloc", (this, ptr, size), 0);

async fn free(core: &mut ArmCore, ctx: &mut Context, this: u32, ptr: u32) -> Result<()> {
    tracing::debug!("IHEAP_Free({this:#x}, {ptr:#x})");
    helpers::free(core, ctx.shell, ptr)
}

stub!(str_dup, "IHEAP_StrDup", (this, src), 0);

async fn check_avail(core: &mut ArmCore, _: &mut Context, this: u32, size: u32) -> Result<u32> {
    tracing::debug!("IHEAP_CheckAvail({this:#x}, {size:#x})");
    let Some(total) = size.checked_add(size_of::<Allocation>() as u32) else {
        return Ok(0);
    };
    match Allocator::alloc_list(core, total) {
        Ok(ptr) => {
            Allocator::free(core, ptr, total)?;
            Ok(1)
        }
        Err(WieError::AllocationFailure) => Ok(0),
        Err(err) => Err(err),
    }
}

async fn get_mem_stats(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IHEAP_GetMemStats({this:#x})");
    read_generic(core, ctx.shell + offset_of!(Shell, allocated_bytes) as u32)
}
