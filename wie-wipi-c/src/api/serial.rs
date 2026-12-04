use wipi_types::wipic::{WIPICError, WIPICWord};

use crate::{WIPICContext, WIPICMethodResult};

pub async fn open(_context: &mut dyn WIPICContext, port: i32, param: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_srlOpen({port}, {param:#x})");
    Err(WIPICError::Error.into())
}

pub async fn write(_context: &mut dyn WIPICContext, fd: i32, buffer: WIPICWord, size: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_srlWrite({fd}, {buffer:#x}, {size})");
    Err(WIPICError::Error.into())
}

pub async fn set_write_callback(_context: &mut dyn WIPICContext, fd: i32, cb: WIPICWord, param: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_srlSetWriteCB({fd}, {cb:#x}, {param:#x})");
    Err(WIPICError::Error.into())
}

pub async fn close(_context: &mut dyn WIPICContext, fd: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_srlClose({fd})");
    Err(WIPICError::Error.into())
}
