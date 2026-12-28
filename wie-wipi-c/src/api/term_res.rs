use wipi_types::wipic::WIPICError;

use crate::{WIPICMethodResult, context::WIPICContext};

pub async fn get_supported_groups(_context: &mut dyn WIPICContext, res_group: u32, buf_size: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_termResGetSupportedGroups({res_group:#x}, {buf_size})");

    Err(WIPICError::Error.into())
}

pub async fn get_count(_context: &mut dyn WIPICContext, group: u32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_termResGetCount({group:#x})");

    Err(WIPICError::Error.into())
}

pub async fn get_list(_context: &mut dyn WIPICContext, group: u32, buffer: u32, buffer_size: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_termResGetList({group:#x}, {buffer:#x}, {buffer_size})");

    Err(WIPICError::Error.into())
}

pub async fn get_format(_context: &mut dyn WIPICContext, group: u32, name: u32, buffer: u32, buffer_size: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_termResGetFormat({group:#x}, {name:#x}, {buffer:#x}, {buffer_size})");

    Err(WIPICError::Error.into())
}

pub async fn get_size(_context: &mut dyn WIPICContext, group: u32, name: u32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_termResGetSize({group:#x}, {name:#x})");

    Err(WIPICError::Error.into())
}

pub async fn get_ui_name(_context: &mut dyn WIPICContext, group: u32, name: u32, buffer: u32, buffer_size: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_termResGetUIName({group:#x}, {name:#x}, {buffer:#x}, {buffer_size})");

    Err(WIPICError::Error.into())
}

pub async fn read(_context: &mut dyn WIPICContext, group: u32, name: u32, buffer: u32, buffer_size: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub OEMC_termResRead({group:#x}, {name:#x}, {buffer:#x}, {buffer_size})");

    Err(WIPICError::Error.into())
}

pub async fn search(
    _context: &mut dyn WIPICContext,
    group: u32,
    query_type: u32,
    query_name: u32,
    buffer: u32,
    buffer_size: i32,
    mode: i32,
) -> WIPICMethodResult<i32> {
    tracing::warn!("stub OEMC_termResSearch({group:#x}, {query_type:#x}, {query_name:#x}, {buffer:#x}, {buffer_size}, {mode})");

    Err(WIPICError::Error.into())
}
