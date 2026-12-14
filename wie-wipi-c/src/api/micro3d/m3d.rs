use wie_util::Result;

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

pub async fn start(_context: &mut dyn WIPICContext) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_m3d_start()");

    Ok(1)
}
