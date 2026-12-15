use core::mem::offset_of;

use bytemuck::{Pod, Zeroable};

use wie_micro3d::fixed::{Affine, Angle, Fixed, FixedVector, Vector};
use wie_util::{Result, read_generic, write_generic};

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

// Apps reserve the Render object themselves and read the ambient intensity and the light vector back
// directly, so the object's size and these two offsets are part of the ABI.
const RENDER_SIZE: usize = 0xb10;
const AMBIENT_LIGHT_OFFSET: usize = 0xa3c;
const LIGHT_OFFSET: usize = 0xa4c;

// Blending is enabled by default, as in the MascotCapsule v3 Effect3D default.
const ATTRIBUTE_BLEND: i32 = 8;

const PROJECTION_PERSPECTIVE: u32 = 1;
const PROJECTION_ORTHOGRAPHIC: u32 = 2;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Vram {
    buffer: WIPICWord,
    width: WIPICWord,
    height: WIPICWord,
    pitch: i32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Projection {
    // PROJECTION_PERSPECTIVE or PROJECTION_ORTHOGRAPHIC; zero until a projection is set.
    kind: u32,
    near: i32,
    far: i32,
    angle: Angle,
    width: i32,
    height: i32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct State {
    // Apps treat a non-zero first word as a live object.
    allocator: WIPICWord,
    vram: Vram,
    view: Affine,
    center_x: i32,
    center_y: i32,
    projection: Projection,
    attribute: i32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Render {
    state: State,
    _reserved0: [u8; AMBIENT_LIGHT_OFFSET - size_of::<State>()],
    ambient_light: Fixed,
    _reserved1: [u8; LIGHT_OFFSET - AMBIENT_LIGHT_OFFSET - size_of::<Fixed>()],
    light: FixedVector,
    _reserved2: [u8; RENDER_SIZE - LIGHT_OFFSET - size_of::<FixedVector>()],
}

const _: () = assert!(size_of::<Render>() == RENDER_SIZE);
const _: () = assert!(offset_of!(Render, ambient_light) == AMBIENT_LIGHT_OFFSET);
const _: () = assert!(offset_of!(Render, light) == LIGHT_OFFSET);

// The light is kept as its travel direction negated, as a unit vector scaled by the intensity.
// Apps restore a saved light from this vector: its direction negated and its length as the intensity.
fn light_vector(direction: Vector, intensity: Fixed) -> FixedVector {
    let unit = direction.normalize();
    FixedVector {
        x: -unit.x * intensity,
        y: -unit.y * intensity,
        z: -unit.z * intensity,
    }
}

pub async fn initialize(context: &mut dyn WIPICContext, this: WIPICWord, allocator: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_initialize({this:#x}, {allocator:#x})");

    let mut render = Render::zeroed();
    render.state.allocator = allocator;
    render.state.attribute = ATTRIBUTE_BLEND;
    // MascotCapsule v3 Light() defaults: direction +z at full intensity, no ambient light.
    render.light = light_vector(Vector { x: 0, y: 0, z: 1 }, Fixed::ONE);
    write_generic(context, this, render)
}

pub async fn finalize(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_finalize({this:#x})");

    write_generic(context, this, Render::zeroed())
}

pub async fn set_vram(
    context: &mut dyn WIPICContext,
    this: WIPICWord,
    width: WIPICWord,
    height: WIPICWord,
    pitch: i32,
    buffer: WIPICWord,
) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setVram({this:#x}, {width}, {height}, {pitch}, {buffer:#x})");

    let mut render: Render = read_generic(context, this)?;
    render.state.vram = Vram {
        buffer,
        width,
        height,
        pitch,
    };
    write_generic(context, this, render)
}

pub async fn set_view_trans(context: &mut dyn WIPICContext, this: WIPICWord, trans: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setViewTrans({this:#x}, {trans:#x})");

    let mut render: Render = read_generic(context, this)?;
    render.state.view = read_generic(context, trans)?;
    write_generic(context, this, render)
}

pub async fn set_screen_center(context: &mut dyn WIPICContext, this: WIPICWord, cx: i32, cy: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setScreenCenter({this:#x}, {cx}, {cy})");

    let mut render: Render = read_generic(context, this)?;
    render.state.center_x = cx;
    render.state.center_y = cy;
    write_generic(context, this, render)
}

pub async fn set_perspective_fov(context: &mut dyn WIPICContext, this: WIPICWord, near: i32, far: i32, angle: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setPerspectiveFov({this:#x}, {near}, {far}, {angle})");

    let mut render: Render = read_generic(context, this)?;
    render.state.projection = Projection {
        kind: PROJECTION_PERSPECTIVE,
        near,
        far,
        angle: Angle(angle),
        ..Zeroable::zeroed()
    };
    write_generic(context, this, render)
}

pub async fn set_orthographic_wh(context: &mut dyn WIPICContext, this: WIPICWord, width: i32, height: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setOrthographicWH({this:#x}, {width}, {height})");

    let mut render: Render = read_generic(context, this)?;
    render.state.projection = Projection {
        kind: PROJECTION_ORTHOGRAPHIC,
        width,
        height,
        ..Zeroable::zeroed()
    };
    write_generic(context, this, render)
}

pub async fn set_attribute(context: &mut dyn WIPICContext, this: WIPICWord, attribute: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setAttribute({this:#x}, {attribute:#x})");

    let mut render: Render = read_generic(context, this)?;
    render.state.attribute = attribute;
    write_generic(context, this, render)
}

pub async fn get_attribute(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<i32> {
    tracing::debug!("OEMC_Micro3D_Render_getAttribute({this:#x})");

    let render: Render = read_generic(context, this)?;
    Ok(render.state.attribute)
}

pub async fn set_ambient_light(context: &mut dyn WIPICContext, this: WIPICWord, intensity: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setAmbientLight({this:#x}, {intensity})");

    let mut render: Render = read_generic(context, this)?;
    render.ambient_light = Fixed(intensity);
    write_generic(context, this, render)
}

pub async fn set_direction_light(context: &mut dyn WIPICContext, this: WIPICWord, direction: WIPICWord, intensity: i32) -> Result<()> {
    let direction: Vector = read_generic(context, direction)?;
    tracing::debug!(
        "OEMC_Micro3D_Render_setDirectionLight({this:#x}, ({}, {}, {}), {intensity})",
        direction.x,
        direction.y,
        direction.z
    );

    let mut render: Render = read_generic(context, this)?;
    render.light = light_vector(direction, Fixed(intensity));
    write_generic(context, this, render)
}

pub async fn set_texture(_context: &mut dyn WIPICContext, this: WIPICWord, texture: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_Render_setTexture({this:#x}, {texture:#x})");

    Ok(1)
}

pub async fn flush(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_Render_flush({this:#x})");

    Ok(1)
}

pub async fn draw_figure(_context: &mut dyn WIPICContext, this: WIPICWord, figure: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_Render_drawFigure({this:#x}, {figure:#x})");

    Ok(1)
}

pub async fn draw_primitive(
    _context: &mut dyn WIPICContext,
    this: WIPICWord,
    primitive_type: i32,
    coord: WIPICWord,
    normal: WIPICWord,
    texcoord: WIPICWord,
    color: WIPICWord,
) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_Render_drawPrimitive({this:#x}, {primitive_type:#x}, {coord:#x}, {normal:#x}, {texcoord:#x}, {color:#x})");

    Ok(1)
}

#[cfg(test)]
mod tests {
    use wie_micro3d::fixed::Vector;
    use wie_util::{Result, read_generic, write_generic};

    use super::{AMBIENT_LIGHT_OFFSET, LIGHT_OFFSET, RENDER_SIZE, initialize, set_ambient_light, set_direction_light};
    use crate::{WIPICContext, test_context::TestContext};

    #[futures_test::test]
    async fn lights_are_readable_at_their_offsets() -> Result<()> {
        let mut context = TestContext::new();
        let render = context.alloc_raw(RENDER_SIZE as _)?;
        let direction = context.alloc_raw(size_of::<Vector>() as _)?;
        write_generic(&mut context, direction, Vector { x: 0, y: -3, z: 4 })?;

        initialize(&mut context, render, 1).await?;
        set_ambient_light(&mut context, render, 0x400).await?;
        set_direction_light(&mut context, render, direction, 0xccc).await?;

        let ambient: i32 = read_generic(&context, render + AMBIENT_LIGHT_OFFSET as u32)?;
        let light: [i32; 3] = read_generic(&context, render + LIGHT_OFFSET as u32)?;
        assert_eq!((ambient, light), (0x400, [0, 1965, -2621]));
        Ok(())
    }
}
