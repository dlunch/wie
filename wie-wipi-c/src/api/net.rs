use alloc::{boxed::Box, vec::Vec};

use wipi_types::wipic::{WIPICError, WIPICWord};

use wie_util::Result;

use crate::{WIPICMethodResult, WIPICResult, context::WIPICContext, method::MethodBody};

pub async fn connect(context: &mut dyn WIPICContext, cb: WIPICWord, param: WIPICWord) -> Result<i32> {
    tracing::warn!("stub MC_netConnect({cb:#x}, {param:#x})");

    struct ConnectCallback {
        cb: WIPICWord,
        param: WIPICWord,
    }

    #[async_trait::async_trait]
    impl MethodBody for ConnectCallback {
        #[tracing::instrument(name = "timer", skip_all)]
        async fn call(&self, context: &mut dyn WIPICContext, _: Box<[WIPICWord]>) -> Result<WIPICResult> {
            context.system().sleep(1).await; // simulate some delay

            context.call_function(self.cb, &[u32::MAX, self.param]).await?; // callback with M_E_ERROR

            Ok(WIPICResult { results: Vec::new() })
        }
    }

    context.spawn(Box::new(ConnectCallback { cb, param }))?;

    Ok(0)
}

pub async fn close(_context: &mut dyn WIPICContext) -> Result<()> {
    tracing::warn!("stub MC_netClose()");

    Ok(())
}

pub async fn socket_close(_context: &mut dyn WIPICContext, fd: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netSocketClose({fd})");

    Err(WIPICError::Error.into())
}

pub async fn socket(_context: &mut dyn WIPICContext, domain: i32, socket_type: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netSocket({domain}, {socket_type})");
    Err(WIPICError::Error.into())
}

pub async fn socket_connect(
    _context: &mut dyn WIPICContext,
    fd: i32,
    address: WIPICWord,
    port: WIPICWord,
    cb: WIPICWord,
    param: WIPICWord,
) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netSocketConnect({fd}, {address:#x}, {port}, {cb:#x}, {param:#x})");
    Err(WIPICError::Error.into())
}

pub async fn socket_write(_context: &mut dyn WIPICContext, fd: i32, buffer: WIPICWord, length: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netSocketWrite({fd}, {buffer:#x}, {length})");
    Err(WIPICError::Error.into())
}

pub async fn socket_read(_context: &mut dyn WIPICContext, fd: i32, buffer: WIPICWord, length: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netSocketRead({fd}, {buffer:#x}, {length})");
    Err(WIPICError::Error.into())
}

pub async fn set_read_callback(_context: &mut dyn WIPICContext, fd: i32, cb: WIPICWord, param: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netSetReadCB({fd}, {cb:#x}, {param:#x})");
    Err(WIPICError::Error.into())
}

pub async fn set_write_callback(_context: &mut dyn WIPICContext, fd: i32, cb: WIPICWord, param: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netSetWriteCB({fd}, {cb:#x}, {param:#x})");

    Err(WIPICError::Error.into())
}

pub async fn socket_send_to(
    _context: &mut dyn WIPICContext,
    fd: i32,
    buffer: WIPICWord,
    length: i32,
    address: WIPICWord,
    port: WIPICWord,
) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netSocketSendTo({fd}, {buffer:#x}, {length}, {address:#x}, {port:#x})");

    Err(WIPICError::BadFileDescriptor.into())
}

pub async fn socket_rcv_from(
    _context: &mut dyn WIPICContext,
    fd: i32,
    buffer: WIPICWord,
    length: i32,
    ptr_address: WIPICWord,
    ptr_port: WIPICWord,
) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netSocketRcvFrom({fd}, {buffer:#x}, {length}, {ptr_address:#x}, {ptr_port:#x})");

    Err(WIPICError::BadFileDescriptor.into())
}

pub async fn get_host_addr(
    _context: &mut dyn WIPICContext,
    dns_server: i32,
    hostname: WIPICWord,
    cb: WIPICWord,
    param: WIPICWord,
) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netGetHostAddr({dns_server:#x}, {hostname:#x}, {cb:#x}, {param:#x})");

    Err(WIPICError::Error.into())
}

pub async fn http_open(_context: &mut dyn WIPICContext, url: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netHttpOpen({url:#x})");

    Err(WIPICError::Error.into())
}

pub async fn http_connect(_context: &mut dyn WIPICContext, fd: i32, cb: WIPICWord, param: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netHttpConnect({fd}, {cb:#x}, {param:#x})");

    Err(WIPICError::BadFileDescriptor.into())
}

pub async fn http_close(_context: &mut dyn WIPICContext, fd: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netHttpClose({fd})");

    Err(WIPICError::BadFileDescriptor.into())
}
