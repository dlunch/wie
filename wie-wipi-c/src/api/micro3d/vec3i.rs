use glam::IVec3;

use wie_micro3d::fixed::FixedVector;
use wie_util::{Result, read_generic, write_generic};

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

pub async fn cross2(context: &mut dyn WIPICContext, this: WIPICWord, u: WIPICWord, v: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Vec3i_cross2({this:#x}, {u:#x}, {v:#x})");

    let u: IVec3 = read_generic(context, u)?;
    let v: IVec3 = read_generic(context, v)?;
    write_generic(context, this, u.cross(v))
}

pub async fn normalize12(context: &mut dyn WIPICContext, this: WIPICWord, src: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Vec3i_normalize12({this:#x}, {src:#x})");

    let src: IVec3 = read_generic(context, src)?;
    write_generic(context, this, FixedVector::unit(src))
}
