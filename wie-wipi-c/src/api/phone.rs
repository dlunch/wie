use wipi_types::wipic::WIPICWord;

use wie_util::Result;

use crate::WIPICContext;

use super::M_E_ERROR;

pub async fn call_place(_context: &mut dyn WIPICContext, phone_number: WIPICWord) -> Result<i32> {
    tracing::warn!("stub MC_phnCallPlace({phone_number:#x})");

    Ok(M_E_ERROR)
}
