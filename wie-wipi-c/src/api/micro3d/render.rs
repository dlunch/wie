use alloc::{vec, vec::Vec};

use bytemuck::{Pod, Zeroable, cast_slice, cast_slice_mut};
use glam::{DVec3, IVec3};

use wie_backend::{
    canvas::{Canvas, Clip, ImageBufferCanvas, Rgb565Pixel, VecImageBuffer},
    render::target::Target,
};
use wie_micro3d::{
    fixed::{Affine, Angle, Fixed, FixedVector},
    primitive::Command,
    scene::{self, Effect, EnvironmentAttribute, Figure, Layout, Polygon, Primitives, Projection},
};
use wie_util::{Result, read_generic, write_generic};

use wipi_types::wipic::WIPICWord;

use super::{alloc, figure, free, texture};
use crate::context::WIPICContext;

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
struct ProjectionState {
    // PROJECTION_PERSPECTIVE or PROJECTION_ORTHOGRAPHIC; zero until a projection is set.
    kind: u32,
    near: i32,
    far: i32,
    angle: Angle,
    width: i32,
    height: i32,
}

// Polygons submitted since the last flush, in a block from the Render's allocator.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Queue {
    address: WIPICWord,
    length: WIPICWord,
    capacity: WIPICWord,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct IntArray {
    // The array's capacity; the command word gives the length used.
    num: i32,
    array: WIPICWord,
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
    projection: ProjectionState,
    attribute: EnvironmentAttribute,
    // Guest address of the bound Texture object.
    texture: WIPICWord,
    queue: Queue,
}

// Apps reserve the 0xb10-byte Render object themselves and read the ambient intensity at 0xa3c and the light
// vector at 0xa4c back directly, so the object's size and these two offsets are part of the ABI.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Render {
    state: State,
    _reserved0: [u8; 0xa3c - size_of::<State>()],
    ambient_light: Fixed,
    _reserved1: [u8; 0xa4c - 0xa3c - size_of::<Fixed>()],
    light: FixedVector,
    _reserved2: [u8; 0xb10 - 0xa4c - size_of::<FixedVector>()],
}

// The light is kept as its travel direction negated, as a unit vector scaled by the intensity.
// Apps restore a saved light from this vector: its direction negated and its length as the intensity.
fn light_vector(direction: IVec3, intensity: Fixed) -> FixedVector {
    (DVec3::from(FixedVector::unit(direction)) * -intensity.to_f64()).into()
}

pub async fn initialize(context: &mut dyn WIPICContext, this: WIPICWord, allocator: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_initialize({this:#x}, {allocator:#x})");

    let mut render = Render::zeroed();
    render.state.allocator = allocator;
    // Blending is enabled by default, as in the MascotCapsule v3 Effect3D default.
    render.state.attribute = EnvironmentAttribute::SEMI_TRANSPARENT;
    // MascotCapsule v3 Light() defaults: direction +z at full intensity, no ambient light.
    render.light = light_vector(IVec3::Z, Fixed::ONE);
    write_generic(context, this, render)
}

pub async fn finalize(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_finalize({this:#x})");

    let state: State = read_generic(context, this)?;
    if state.queue.address != 0 {
        free(context, state.allocator, state.queue.address).await?;
    }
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
    render.state.projection = ProjectionState {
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
    render.state.projection = ProjectionState {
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
    render.state.attribute = EnvironmentAttribute::from_bits_retain(attribute);
    write_generic(context, this, render)
}

pub async fn get_attribute(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<i32> {
    tracing::debug!("OEMC_Micro3D_Render_getAttribute({this:#x})");

    let render: Render = read_generic(context, this)?;
    Ok(render.state.attribute.bits())
}

pub async fn set_ambient_light(context: &mut dyn WIPICContext, this: WIPICWord, intensity: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setAmbientLight({this:#x}, {intensity})");

    let mut render: Render = read_generic(context, this)?;
    render.ambient_light = Fixed(intensity);
    write_generic(context, this, render)
}

pub async fn set_direction_light(context: &mut dyn WIPICContext, this: WIPICWord, direction: WIPICWord, intensity: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setDirectionLight({this:#x}, {direction:#x}, {intensity})");

    let direction: IVec3 = read_generic(context, direction)?;
    let mut render: Render = read_generic(context, this)?;
    render.light = light_vector(direction, Fixed(intensity));
    write_generic(context, this, render)
}

pub async fn set_texture(context: &mut dyn WIPICContext, this: WIPICWord, texture: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Render_setTexture({this:#x}, {texture:#x})");

    let mut render: Render = read_generic(context, this)?;
    render.state.texture = texture;
    write_generic(context, this, render)?;
    Ok(1)
}

pub async fn flush(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Render_flush({this:#x})");

    let mut render: Render = read_generic(context, this)?;
    let Render {
        state: State { vram, queue, .. },
        ..
    } = render;
    if queue.length == 0 {
        return Ok(1);
    }
    render.state.queue.length = 0;
    write_generic(context, this, render)?;
    if vram.buffer == 0 {
        return Ok(0);
    }

    let mut polygons = vec![Polygon::zeroed(); queue.length as usize];
    context.read_bytes(queue.address, cast_slice_mut(&mut polygons))?;

    // Vram pixels are RGB565 with the pitch counted in pixels.
    let row_pixels = vram.pitch as u32;
    let mut pixels = vec![0u16; (row_pixels * vram.height) as usize];
    context.read_bytes(vram.buffer, cast_slice_mut(&mut pixels))?;
    let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<Rgb565Pixel>::from_raw(row_pixels, vram.height, pixels));
    let clip = Clip {
        x: 0,
        y: 0,
        width: vram.width,
        height: vram.height,
    };
    let mut target = Target::new(&mut canvas, None, false, clip, clip);
    let reader: &dyn WIPICContext = context;
    scene::flush(&mut polygons, &mut target, |handle| texture::decode(reader, handle))?;
    context.write_bytes(vram.buffer, &canvas.image().raw())?;
    Ok(1)
}

pub async fn draw_figure(context: &mut dyn WIPICContext, this: WIPICWord, figure: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Render_drawFigure({this:#x}, {figure:#x})");

    let Some((model, posture)) = figure::decode(context, figure)? else {
        return Ok(0);
    };
    let render: Render = read_generic(context, this)?;
    let Some((layout, effect)) = layout_and_effect(&render) else {
        return Ok(0);
    };
    let figure = Figure {
        model: &model,
        posture: &posture,
        texture: render.state.texture,
    };
    let mut polygons = Vec::new();
    scene::submit_figure(&layout, &effect, &figure, &mut polygons);
    enqueue(context, this, render, &polygons).await
}

pub async fn draw_primitive(
    context: &mut dyn WIPICContext,
    this: WIPICWord,
    command: WIPICWord,
    coord: WIPICWord,
    normal: WIPICWord,
    texcoord: WIPICWord,
    color: WIPICWord,
) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Render_drawPrimitive({this:#x}, {command:#x}, {coord:#x}, {normal:#x}, {texcoord:#x}, {color:#x})");

    let Some(command) = Command::decode(command) else {
        return Ok(0);
    };
    let mut arrays: [Vec<i32>; 4] = Default::default();
    for ((values, length), pointer) in arrays.iter_mut().zip(command.array_lengths()).zip([coord, normal, texcoord, color]) {
        if length == 0 {
            continue;
        }
        // An array shorter than the command needs draws nothing (Graphics3D.renderPrimitives).
        if pointer == 0 {
            return Ok(0);
        }
        let array: IntArray = read_generic(context, pointer)?;
        if (array.num as usize) < length {
            return Ok(0);
        }
        values.resize(length, 0);
        context.read_bytes(array.array, cast_slice_mut(values))?;
    }

    let render: Render = read_generic(context, this)?;
    let Some((layout, effect)) = layout_and_effect(&render) else {
        return Ok(0);
    };
    let [coords, normals, texture_coords, colors] = &arrays;
    let primitives = Primitives {
        command,
        coords: cast_slice(coords),
        normals: cast_slice(normals),
        texture_coords: cast_slice(texture_coords),
        colors: cast_slice(colors),
        texture: render.state.texture,
    };
    let mut polygons = Vec::new();
    scene::submit_primitives(&layout, &effect, &primitives, &mut polygons);
    enqueue(context, this, render, &polygons).await
}

/// The Render's current layout and effect, or None until a projection is set.
fn layout_and_effect(render: &Render) -> Option<(Layout, Effect)> {
    let state = &render.state;
    let projection = match state.projection.kind {
        PROJECTION_PERSPECTIVE => Projection::Perspective {
            near: state.projection.near,
            far: state.projection.far,
            angle: state.projection.angle,
        },
        PROJECTION_ORTHOGRAPHIC => Projection::Orthographic {
            width: state.projection.width,
            height: state.projection.height,
        },
        _ => return None,
    };
    let layout = Layout {
        view: state.view.into(),
        projection,
        center: (state.center_x, state.center_y),
        target_size: (state.vram.width, state.vram.height),
    };
    let effect = Effect {
        attribute: state.attribute,
        ambient: render.ambient_light,
        light: render.light,
    };
    Some((layout, effect))
}

/// Appends `polygons` to the Render's queue for the next flush.
async fn enqueue(context: &mut dyn WIPICContext, this: WIPICWord, mut render: Render, polygons: &[Polygon]) -> Result<WIPICWord> {
    let allocator = render.state.allocator;
    // The queue grows by moving to a larger block: apps' realloc does not keep the contents.
    let queue = &mut render.state.queue;
    let length = queue.length + polygons.len() as u32;
    if length > queue.capacity {
        let capacity = length.max(queue.capacity * 2);
        let address = alloc(context, allocator, capacity * size_of::<Polygon>() as u32).await?;
        if address == 0 {
            return Ok(0);
        }
        if queue.address != 0 {
            let mut queued = vec![0u8; queue.length as usize * size_of::<Polygon>()];
            context.read_bytes(queue.address, &mut queued)?;
            context.write_bytes(address, &queued)?;
            free(context, allocator, queue.address).await?;
        }
        queue.address = address;
        queue.capacity = capacity;
    }
    context.write_bytes(queue.address + queue.length * size_of::<Polygon>() as u32, cast_slice(polygons))?;
    queue.length = length;
    write_generic(context, this, render)?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use core::mem::offset_of;

    use glam::IVec3;
    use wie_util::{Result, read_generic, write_generic};

    use super::{Render, initialize, set_ambient_light, set_direction_light};
    use crate::{WIPICContext, test_context::TestContext};

    #[futures_test::test]
    async fn lights_are_readable_at_their_offsets() -> Result<()> {
        let mut context = TestContext::new();
        let render = context.alloc_raw(size_of::<Render>() as _)?;
        let direction = context.alloc_raw(size_of::<IVec3>() as _)?;
        write_generic(&mut context, direction, IVec3::new(0, -3, 4))?;

        initialize(&mut context, render, 1).await?;
        set_ambient_light(&mut context, render, 0x400).await?;
        set_direction_light(&mut context, render, direction, 0xccc).await?;

        let ambient: i32 = read_generic(&context, render + offset_of!(Render, ambient_light) as u32)?;
        let light: [i32; 3] = read_generic(&context, render + offset_of!(Render, light) as u32)?;
        assert_eq!((ambient, light), (0x400, [0, 1966, -2621]));
        Ok(())
    }
}
