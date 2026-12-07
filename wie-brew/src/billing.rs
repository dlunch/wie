use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::{
    Context, Method, Object, allocate,
    sdk::{AEE_NET_ENETDOWN, AEE_NET_ENOTCONN, AEE_NET_ERROR, SUCCESS},
    shell::{cancel_owner, schedule},
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Billing {
    base: Object,
    manager: u32,
    socket: u32,
}

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(
        core,
        Billing {
            base: Object { vt, refs: 1 },
            ..Billing::zeroed()
        },
    )
}

pub const METHODS: &[Method] = methods![add_ref, release, set_net_mgr, connect, set_reserved_header_data, write];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IEB_KTF_Com.AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IEB_KTF_Com.Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        cancel_owner(core, ctx.shell, this)?;
        Allocator::free(core, this, size_of::<Billing>() as u32)?;
    }
    Ok(refs)
}

async fn set_net_mgr(core: &mut ArmCore, _: &mut Context, this: u32, manager: u32, socket: u32) -> Result<()> {
    tracing::debug!("IEB_KTF_Com.SetNetMgr({this:#x}, {manager:#x}, {socket:#x})");
    let mut billing: Billing = read_generic(core, this)?;
    billing.manager = manager;
    billing.socket = socket;
    write_generic(core, this, billing)
}

async fn connect(core: &mut ArmCore, ctx: &mut Context, this: u32, callback: u32, user: u32, options: u32) -> Result<u32> {
    tracing::debug!("IEB_KTF_Com.Connect({this:#x}, {callback:#x}, {user:#x}, {options:#x})");
    if callback == 0 {
        return Ok(AEE_NET_ERROR);
    }
    let billing: Billing = read_generic(core, this)?;
    let error = if billing.manager == 0 || billing.socket == 0 {
        AEE_NET_ENOTCONN
    } else {
        AEE_NET_ENETDOWN
    };
    schedule(core, &ctx.system, ctx.shell, this, 0, callback, &[user, error])?;
    Ok(SUCCESS)
}

stub!(set_reserved_header_data, "IEB_KTF_Com.SetReservedHeaderData", (this, header));

async fn write(_: &mut ArmCore, _: &mut Context, this: u32, data: u32, length: u32, address: u32, port: u32) -> Result<u32> {
    tracing::debug!("IEB_KTF_Com.Write({this:#x}, {data:#x}, {length:#x}, {address:#x}, {port:#x})");
    Ok(AEE_NET_ERROR)
}
