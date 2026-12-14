use wie_micro3d::fixed;
use wie_util::Result;

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

pub async fn i_sqrt(_context: &mut dyn WIPICContext, x: WIPICWord) -> Result<i32> {
    tracing::debug!("OEMC_Micro3D_Util3D_iSqrt({x})");

    Ok(fixed::sqrt(x))
}

pub async fn sin12(_context: &mut dyn WIPICContext, angle: i32) -> Result<i32> {
    tracing::debug!("OEMC_Micro3D_Util3D_sin12({angle})");

    Ok(fixed::sin(angle))
}

pub async fn cos12(_context: &mut dyn WIPICContext, angle: i32) -> Result<i32> {
    tracing::debug!("OEMC_Micro3D_Util3D_cos12({angle})");

    Ok(fixed::cos(angle))
}
