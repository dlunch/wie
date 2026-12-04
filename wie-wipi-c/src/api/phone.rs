use wipi_types::wipic::{WIPICError, WIPICWord};

use crate::{WIPICContext, WIPICMethodResult};

pub async fn call_place(_context: &mut dyn WIPICContext, phone_number: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_phnCallPlace({phone_number:#x})");

    Err(WIPICError::Error.into())
}

pub async fn sms_send(
    _context: &mut dyn WIPICContext,
    service: WIPICWord,
    phone_number: WIPICWord,
    buffer: WIPICWord,
    length: i32,
) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_phnSmsSend({service:#x}, {phone_number:#x}, {buffer:#x}, {length})");

    Err(WIPICError::Error.into())
}
