use wie_util::Result;

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

use super::M_E_NOTSUP;

pub async fn back_light(
    _context: &mut dyn WIPICContext,
    id: WIPICWord,
    on_off: WIPICWord,
    color: WIPICWord,
    timeout: WIPICWord,
) -> Result<WIPICWord> {
    tracing::warn!("stub MC_miscBackLight({id}, {on_off}, {color}, {timeout})");

    Ok(0)
}

// The name describes the observed LGT service request ABI.
pub async fn oem_service_call(_context: &mut dyn WIPICContext, selector: WIPICWord, service: WIPICWord, request: WIPICWord) -> Result<i32> {
    tracing::warn!("stub oem_service_call({selector:#x}, {service:#x}, {request:#x})");

    Ok(M_E_NOTSUP)
}
