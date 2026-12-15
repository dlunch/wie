use wie_micro3d::fixed::{Affine, Angle, FixedVector, Vector};
use wie_util::{Result, read_generic, write_generic};

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

pub async fn set_identity(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Atrans3i_setIdentity({this:#x})");

    write_generic(context, this, Affine::IDENTITY)
}

pub async fn trans_point(context: &mut dyn WIPICContext, this: WIPICWord, src: WIPICWord, dst: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Atrans3i_transPoint({this:#x}, {src:#x}, {dst:#x})");

    let transform: Affine = read_generic(context, this)?;
    let src: Vector = read_generic(context, src)?;
    write_generic(context, dst, transform.transform(src))
}

pub async fn multiply(context: &mut dyn WIPICContext, this: WIPICWord, t: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Atrans3i_multiply({this:#x}, {t:#x})");

    let left: Affine = read_generic(context, this)?;
    let right: Affine = read_generic(context, t)?;
    write_generic(context, this, left.multiply(right))
}

pub async fn multiply2(context: &mut dyn WIPICContext, this: WIPICWord, t1: WIPICWord, t2: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Atrans3i_multiply2({this:#x}, {t1:#x}, {t2:#x})");

    let left: Affine = read_generic(context, t1)?;
    let right: Affine = read_generic(context, t2)?;
    write_generic(context, this, left.multiply(right))
}

pub async fn set_rotate_x(context: &mut dyn WIPICContext, this: WIPICWord, angle: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Atrans3i_setRotateX({this:#x}, {angle})");

    let mut transform: Affine = read_generic(context, this)?;
    transform.set_rotation_x(Angle(angle));
    write_generic(context, this, transform)
}

pub async fn set_rotate_y(context: &mut dyn WIPICContext, this: WIPICWord, angle: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Atrans3i_setRotateY({this:#x}, {angle})");

    let mut transform: Affine = read_generic(context, this)?;
    transform.set_rotation_y(Angle(angle));
    write_generic(context, this, transform)
}

pub async fn set_rotate_z(context: &mut dyn WIPICContext, this: WIPICWord, angle: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Atrans3i_setRotateZ({this:#x}, {angle})");

    let mut transform: Affine = read_generic(context, this)?;
    transform.set_rotation_z(Angle(angle));
    write_generic(context, this, transform)
}

pub async fn set_rotate_v(context: &mut dyn WIPICContext, this: WIPICWord, axis: WIPICWord, angle: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Atrans3i_setRotateV({this:#x}, {axis:#x}, {angle})");

    let mut transform: Affine = read_generic(context, this)?;
    let axis: FixedVector = read_generic(context, axis)?;
    transform.set_rotation_axis(axis, Angle(angle));
    write_generic(context, this, transform)
}

pub async fn set_view_trans(context: &mut dyn WIPICContext, this: WIPICWord, position: WIPICWord, look: WIPICWord, up: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Atrans3i_setViewTrans({this:#x}, {position:#x}, {look:#x}, {up:#x})");

    let position: Vector = read_generic(context, position)?;
    let look: Vector = read_generic(context, look)?;
    let up: Vector = read_generic(context, up)?;
    write_generic(context, this, Affine::view(position, look, up))
}
