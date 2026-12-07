use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::{
    Context, Method, Object, allocate,
    sdk::{AEE_NET_ENETDOWN, AEE_NET_ERROR, AEE_NET_ESOCKNOSUPPORT, AEE_SOCK_DGRAM},
    shell::{Shell, cancel_owner, schedule},
    socket,
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Manager {
    base: Object,
    socket_vt: u32,
    linger: u32,
    error: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Callback {
    next: u32,
    context: u32,
    cancel: u32,
    cancel_data: u32,
    notify: u32,
    user: u32,
    reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DnsResult {
    result: u32,
    addresses: [u32; 4],
}

pub fn new(core: &mut ArmCore, vt: u32, socket_vt: u32) -> Result<u32> {
    allocate(
        core,
        Manager {
            base: Object { vt, refs: 1 },
            socket_vt,
            linger: 30,
            error: 0,
        },
    )
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct DnsThunks {
    cancel: u32,
    complete: u32,
}

pub fn register_callbacks(core: &mut ArmCore, ctx: &Context) -> Result<DnsThunks> {
    const DNS_CANCEL: u32 = 17;
    const DNS_COMPLETE: u32 = 18;
    core.register_svc_handler(DNS_CANCEL, cancel_dns, ctx)?;
    core.register_svc_handler(DNS_COMPLETE, complete_dns, ctx)?;
    Ok(DnsThunks {
        cancel: core.make_svc_stub(DNS_CANCEL, 0u32)?,
        complete: core.make_svc_stub(DNS_COMPLETE, 0u32)?,
    })
}

async fn cancel_dns(core: &mut ArmCore, ctx: &mut Context, ptr: u32) -> Result<()> {
    let mut cb: Callback = read_generic(core, ptr)?;
    cb.cancel = 0;
    cb.cancel_data = 0;
    write_generic(core, ptr, cb)?;
    cancel_owner(core, ctx.shell, ptr)
}

async fn complete_dns(core: &mut ArmCore, _: &mut Context, ptr: u32) -> Result<()> {
    let mut cb: Callback = read_generic(core, ptr)?;
    let result = cb.cancel_data;
    cb.cancel = 0;
    cb.cancel_data = 0;
    write_generic(core, ptr, cb)?;
    write_generic(
        core,
        result,
        DnsResult {
            result: AEE_NET_ENETDOWN,
            addresses: [0; 4],
        },
    )?;
    core.run_function::<()>(cb.notify, &[cb.user]).await
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    set_mask,
    get_host_by_name,
    get_last_error,
    open_socket,
    net_status,
    get_my_ip_addr,
    set_linger,
    on_event,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("INETMGR_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("INETMGR_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<Manager>() as u32)?;
    }
    Ok(refs)
}

async fn set_mask(_: &mut ArmCore, _: &mut Context, this: u32, mask: u32) -> Result<()> {
    tracing::debug!("INOTIFIER_SetMask({this:#x}, {mask:#x})");
    Ok(())
}

async fn get_host_by_name(core: &mut ArmCore, ctx: &mut Context, this: u32, result: u32, hostname: u32, callback: u32) -> Result<()> {
    tracing::debug!("INETMGR_GetHostByName({this:#x}, {result:#x}, {hostname:#x}, {callback:#x})");
    let cb: Callback = read_generic(core, callback)?;
    if cb.cancel != 0 {
        core.run_function::<()>(cb.cancel, &[callback]).await?;
    }
    let state: Shell = read_generic(core, ctx.shell)?;
    let mut cb: Callback = read_generic(core, callback)?;
    cb.cancel = state.dns.cancel;
    cb.cancel_data = result;
    write_generic(core, callback, cb)?;
    schedule(core, &ctx.system, ctx.shell, callback, 0, state.dns.complete, &[callback])
}

async fn get_last_error(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("INETMGR_GetLastError({this:#x})");
    read_generic(core, this + offset_of!(Manager, error) as u32)
}

async fn open_socket(core: &mut ArmCore, _: &mut Context, this: u32, socket_type: u32) -> Result<u32> {
    tracing::debug!("INETMGR_OpenSocket({this:#x}, {socket_type:#x})");
    if socket_type > AEE_SOCK_DGRAM {
        write_generic(core, this + offset_of!(Manager, error) as u32, AEE_NET_ESOCKNOSUPPORT)?;
        return Ok(0);
    }
    let vt = read_generic(core, this + offset_of!(Manager, socket_vt) as u32)?;
    socket::new(core, vt)
}

stub!(net_status, "INETMGR_NetStatus", (this, status), AEE_NET_ERROR);

async fn get_my_ip_addr(_: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("INETMGR_GetMyIPAddr({this:#x})");
    Ok(0)
}

async fn set_linger(core: &mut ArmCore, _: &mut Context, this: u32, seconds: u32) -> Result<u32> {
    tracing::debug!("INETMGR_SetLinger({this:#x}, {seconds:#x})");
    let field = this + offset_of!(Manager, linger) as u32;
    let previous = read_generic(core, field)?;
    write_generic(core, field, u32::from(seconds as u16))?;
    Ok(previous)
}

stub!(on_event, "INETMGR_OnEvent", (this, callback, user, register));
