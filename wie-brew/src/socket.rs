use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::{
    Context, Method, Object, allocate,
    sdk::{AEE_NET_EFAULT, AEE_NET_ENETDOWN, AEE_NET_ENOTCONN, AEE_NET_ERROR, SUCCESS},
    shell::{cancel_owner, schedule},
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Notify {
    callback: u32,
    user: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Socket {
    base: Object,
    error: u32,
    readable: Notify,
    writeable: Notify,
}

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(
        core,
        Socket {
            base: Object { vt, refs: 1 },
            ..Socket::zeroed()
        },
    )
}

fn register_notify(core: &mut ArmCore, ctx: &Context, field: u32, callback: u32, user: u32) -> Result<()> {
    cancel_owner(core, ctx.shell, field)?;
    write_generic(core, field, Notify { callback, user })?;
    if callback != 0 {
        schedule(core, &ctx.system, ctx.shell, field, 0, callback, &[user])?;
    }
    Ok(())
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    readable,
    read,
    cancel,
    get_peer_name,
    get_last_error,
    connect,
    bind,
    write,
    write_v,
    read_v,
    send_to,
    recv_from,
    writeable,
    io_ctl,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISocket.AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISocket.Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        cancel_owner(core, ctx.shell, this)?;
        cancel_owner(core, ctx.shell, this + offset_of!(Socket, readable) as u32)?;
        cancel_owner(core, ctx.shell, this + offset_of!(Socket, writeable) as u32)?;
        Allocator::free(core, this, size_of::<Socket>() as u32)?;
    }
    Ok(refs)
}

async fn readable(core: &mut ArmCore, ctx: &mut Context, this: u32, callback: u32, user: u32) -> Result<()> {
    tracing::debug!("ISocket.Readable({this:#x}, {callback:#x}, {user:#x})");
    register_notify(core, ctx, this + offset_of!(Socket, readable) as u32, callback, user)
}

async fn read(core: &mut ArmCore, _: &mut Context, this: u32, buffer: u32, size: u32) -> Result<u32> {
    tracing::debug!("ISocket.Read({this:#x}, {buffer:#x}, {size:#x})");
    write_generic(core, this + offset_of!(Socket, error) as u32, AEE_NET_ENOTCONN)?;
    Ok(AEE_NET_ERROR)
}

async fn cancel(core: &mut ArmCore, ctx: &mut Context, this: u32, callback: u32, user: u32) -> Result<()> {
    tracing::debug!("ISocket.Cancel({this:#x}, {callback:#x}, {user:#x})");
    for offset in [offset_of!(Socket, readable), offset_of!(Socket, writeable)] {
        let field = this + offset as u32;
        let pending: Notify = read_generic(core, field)?;
        if (callback == 0 && user == 0) || (callback == pending.callback && user == pending.user) {
            cancel_owner(core, ctx.shell, field)?;
            write_generic(core, field, Notify::zeroed())?;
        }
    }
    Ok(())
}

async fn get_peer_name(core: &mut ArmCore, _: &mut Context, this: u32, address: u32, port: u32) -> Result<u32> {
    tracing::debug!("ISocket.GetPeerName({this:#x}, {address:#x}, {port:#x})");
    write_generic(core, this + offset_of!(Socket, error) as u32, AEE_NET_ENOTCONN)?;
    Ok(AEE_NET_ERROR)
}

async fn get_last_error(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISocket.GetLastError({this:#x})");
    read_generic(core, this + offset_of!(Socket, error) as u32)
}

async fn connect(core: &mut ArmCore, ctx: &mut Context, this: u32, address: u32, port: u32, callback: u32, user: u32) -> Result<u32> {
    tracing::debug!("ISocket.Connect({this:#x}, {address:#x}, {port:#x}, {callback:#x}, {user:#x})");
    let error = if callback == 0 { AEE_NET_EFAULT } else { AEE_NET_ENETDOWN };
    write_generic(core, this + offset_of!(Socket, error) as u32, error)?;
    if callback == 0 {
        return Ok(AEE_NET_ERROR);
    }
    schedule(core, &ctx.system, ctx.shell, this, 0, callback, &[user, error])?;
    Ok(SUCCESS)
}

stub!(bind, "ISocket.Bind", (this, address, port), AEE_NET_ERROR);

stub!(write, "ISocket.Write", (this, buffer, size), AEE_NET_ERROR);

stub!(write_v, "ISocket.WriteV", (this, vectors, count), AEE_NET_ERROR);

stub!(read_v, "ISocket.ReadV", (this, vectors, count), AEE_NET_ERROR);

stub!(send_to, "ISocket.SendTo", (this, buffer, size, flags, address, port), AEE_NET_ERROR);

stub!(recv_from, "ISocket.RecvFrom", (this, buffer, size, flags, address, port), AEE_NET_ERROR);

async fn writeable(core: &mut ArmCore, ctx: &mut Context, this: u32, callback: u32, user: u32) -> Result<()> {
    tracing::debug!("ISocket.Writeable({this:#x}, {callback:#x}, {user:#x})");
    register_notify(core, ctx, this + offset_of!(Socket, writeable) as u32, callback, user)
}

stub!(io_ctl, "ISocket.IOCtl", (this, request, argument), AEE_NET_ERROR);
