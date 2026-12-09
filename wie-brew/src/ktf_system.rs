use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::{Context, Method, Object, shell::Shell};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SystemInfo {
    model: [u8; 10],
    min: [u8; 16],
    channel: [u8; 2],
    sid: u16,
    nid: u16,
    bid: u16,
    bsc_id: u16,
    best_pn: u16,
}

pub const METHODS: &[Method] = methods![add_ref, release, get_sys_info];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IEB_KTF_SYSTEM_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IEB_KTF_SYSTEM_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<Object>() as u32)?;
    }
    Ok(refs)
}

async fn get_sys_info(core: &mut ArmCore, ctx: &mut Context, this: u32, info: u32) -> Result<u32> {
    tracing::debug!("IEB_KTF_SYSTEM_GetSysInfo({this:#x}, {info:#x})");
    if info == 0 {
        return Ok(0);
    }
    let state: Shell = read_generic(core, ctx.shell)?;
    // No serving-cell data is available on the offline handset.
    let mut handset = SystemInfo {
        min: state.phone,
        ..SystemInfo::zeroed()
    };
    handset.model[..3].copy_from_slice(b"wie");
    write_generic(core, info, handset)?;
    Ok(1)
}
