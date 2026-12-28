use alloc::{vec, vec::Vec};

use bytemuck::{Pod, Zeroable, cast_slice, cast_slice_mut};
use glam::{IVec2, IVec3};

use wie_backend::{
    canvas::{Canvas, Clip, ImageBufferCanvas, Rgb565Pixel, VecImageBuffer},
    render::target::Target,
};
use wie_micro3d::{
    command_list::{self, ListCommand},
    fixed::{Affine, Angle, Fixed, FixedVector},
    primitive::Command,
    scene::{self, Effect, EnvironmentAttribute, Layout, Polygon, Primitives, Projection, SpecialPrimitiveOrder, TextureHandle},
};
use wie_util::{Result, read_generic, write_generic};

use wipi_types::wipic::WIPICWord;

use super::{IAllocator, figure, texture};
use crate::context::WIPICContext;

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
struct ClipRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

// Zero until a projection is set.
#[derive(Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(transparent)]
struct ProjectionKind(u32);

impl ProjectionKind {
    const PERSPECTIVE: Self = Self(1);
    const ORTHOGRAPHIC: Self = Self(2);
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct ProjectionState {
    kind: ProjectionKind,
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
    allocator: IAllocator,
    vram: Vram,
    clip: ClipRect,
    view: Affine,
    center_x: i32,
    center_y: i32,
    projection: ProjectionState,
    attribute: EnvironmentAttribute,
    // Guest address of the bound Texture object, 0 if none.
    texture: WIPICWord,
    // Guest address of the sphere map's Texture object, 0 if none.
    sphere_texture: WIPICWord,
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

impl Render {
    /// The current layout, or None until a projection is set.
    fn layout(&self) -> Option<Layout> {
        let state = &self.state;
        let projection = match state.projection.kind {
            ProjectionKind::PERSPECTIVE => Projection::Perspective {
                near: state.projection.near,
                far: state.projection.far,
                angle: state.projection.angle,
            },
            // The native orthographic projection never clips against z.
            ProjectionKind::ORTHOGRAPHIC => Projection::Orthographic {
                near: i32::MIN,
                far: i32::MAX,
                width: state.projection.width,
                height: state.projection.height,
            },
            _ => return None,
        };
        Some(Layout {
            view: state.view.into(),
            projection,
            center: IVec2::new(state.center_x, state.center_y),
            target_size: IVec2::new(state.vram.width as i32, state.vram.height as i32),
        })
    }

    fn effect(&self) -> Effect {
        Effect {
            attribute: self.state.attribute,
            ambient: self.ambient_light,
            light: self.light,
            sphere_texture: TextureHandle::new(self.state.sphere_texture),
        }
    }

    /// Queues the primitives for the next flush and stores the Render at `this`.
    async fn enqueue_primitives(
        self,
        context: &mut dyn WIPICContext,
        this: WIPICWord,
        command: Command,
        arrays: &[Vec<i32>; 4],
    ) -> Result<WIPICWord> {
        let Some(layout) = self.layout() else {
            return Ok(0);
        };
        let primitives = Primitives::new(command, arrays, TextureHandle::new(self.state.texture));
        let mut polygons = Vec::new();
        scene::submit_primitives(&layout, &self.effect(), &primitives, &mut polygons);
        self.enqueue(context, this, &polygons).await
    }

    /// Appends `polygons` to the queue for the next flush and stores the Render at `this`.
    async fn enqueue(mut self, context: &mut dyn WIPICContext, this: WIPICWord, polygons: &[Polygon]) -> Result<WIPICWord> {
        let allocator = self.state.allocator;
        // The queue grows by moving to a larger block: apps' realloc does not keep the contents.
        let queue = &mut self.state.queue;
        let length = queue.length + polygons.len() as u32;
        if length > queue.capacity {
            let capacity = length.max(queue.capacity * 2);
            let address = allocator.alloc(context, capacity * size_of::<Polygon>() as u32).await?;
            if address == 0 {
                return Ok(0);
            }
            if queue.address != 0 {
                let mut queued = vec![0u8; queue.length as usize * size_of::<Polygon>()];
                context.read_bytes(queue.address, &mut queued)?;
                context.write_bytes(address, &queued)?;
                allocator.free(context, queue.address).await?;
            }
            queue.address = address;
            queue.capacity = capacity;
        }
        context.write_bytes(queue.address + queue.length * size_of::<Polygon>() as u32, cast_slice(polygons))?;
        queue.length = length;
        write_generic(context, this, self)?;
        Ok(1)
    }
}

pub async fn initialize(context: &mut dyn WIPICContext, this: WIPICWord, allocator: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_initialize({this:#x}, {allocator:#x})");

    let mut render = Render::zeroed();
    render.state.allocator = IAllocator(allocator);
    // Blending is enabled by default, as in the MascotCapsule v3 Effect3D default.
    render.state.attribute = EnvironmentAttribute::SEMI_TRANSPARENT;
    // MascotCapsule v3 Light() defaults: direction +z at full intensity, no ambient light.
    render.light = Effect::light_vector(IVec3::Z, Fixed::ONE);
    write_generic(context, this, render)
}

pub async fn finalize(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_finalize({this:#x})");

    let state: State = read_generic(context, this)?;
    if state.queue.address != 0 {
        state.allocator.free(context, state.queue.address).await?;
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
    render.state.clip = ClipRect {
        left: 0,
        top: 0,
        right: width as i32,
        bottom: height as i32,
    };
    write_generic(context, this, render)
}

pub async fn set_vram_giga(
    context: &mut dyn WIPICContext,
    this: WIPICWord,
    width: WIPICWord,
    height: WIPICWord,
    pitch: i32,
    buffer: WIPICWord,
) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setVramGiga({this:#x}, {width}, {height}, {pitch}, {buffer:#x})");

    set_vram(context, this, width, height, pitch, buffer).await
}

pub async fn set_clip_rect(context: &mut dyn WIPICContext, this: WIPICWord, left: i32, top: i32, right: i32, bottom: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Render_setClipRect({this:#x}, {left}, {top}, {right}, {bottom})");

    let mut render: Render = read_generic(context, this)?;
    render.state.clip = ClipRect { left, top, right, bottom };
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
        kind: ProjectionKind::PERSPECTIVE,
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
        kind: ProjectionKind::ORTHOGRAPHIC,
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
    // Apps restore a saved light from this vector: its direction negated and its length as the intensity.
    render.light = Effect::light_vector(direction, Fixed(intensity));
    write_generic(context, this, render)
}

pub async fn set_texture(context: &mut dyn WIPICContext, this: WIPICWord, texture: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Render_setTexture({this:#x}, {texture:#x})");

    let mut render: Render = read_generic(context, this)?;
    render.state.texture = texture;
    write_generic(context, this, render)?;
    Ok(1)
}

pub async fn set_sphere_texture(context: &mut dyn WIPICContext, this: WIPICWord, texture: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Render_setSphereTexture({this:#x}, {texture:#x})");

    let mut render: Render = read_generic(context, this)?;
    render.state.sphere_texture = texture;
    write_generic(context, this, render)?;
    Ok(1)
}

pub async fn flush(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Render_flush({this:#x})");

    let mut render: Render = read_generic(context, this)?;
    let Render {
        state: State { vram, clip, queue, .. },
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
    let viewport = Clip {
        x: 0,
        y: 0,
        width: vram.width,
        height: vram.height,
    };
    let clip = Clip {
        x: clip.left,
        y: clip.top,
        width: (clip.right - clip.left).max(0) as u32,
        height: (clip.bottom - clip.top).max(0) as u32,
    };
    let mut target = Target::new(&mut canvas, None, false, viewport, clip);
    let reader: &dyn WIPICContext = context;
    // The native engine sorts points, lines and point sprites by depth with the polygons.
    scene::flush(&mut polygons, &mut target, SpecialPrimitiveOrder::Depth, |handle| {
        texture::texture(reader, handle.get())
    })?;
    context.write_bytes(vram.buffer, &canvas.image().raw())?;
    Ok(1)
}

pub async fn draw_figure(context: &mut dyn WIPICContext, this: WIPICWord, figure: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Render_drawFigure({this:#x}, {figure:#x})");

    let Some(posed_model) = figure::posed_model(context, figure)? else {
        return Ok(0);
    };
    let render: Render = read_generic(context, this)?;
    let Some(layout) = render.layout() else {
        return Ok(0);
    };
    // drawFigure draws a figure's texture k with texture slot k; setTexture binds slot 0.
    let textures = [TextureHandle::new(render.state.texture)];
    let mut polygons = Vec::new();
    scene::submit_figure(&layout, &render.effect(), &posed_model, &textures, &mut polygons);
    render.enqueue(context, this, &polygons).await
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
    render.enqueue_primitives(context, this, command, &arrays).await
}

pub async fn draw_command_list(context: &mut dyn WIPICContext, this: WIPICWord, command_list: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Render_drawCommandList({this:#x}, {command_list:#x})");

    let array: IntArray = read_generic(context, command_list)?;
    let mut words = vec![0i32; array.num as usize];
    context.read_bytes(array.array, cast_slice_mut(&mut words))?;
    let Some(commands) = command_list::decode(&words) else {
        return Ok(0);
    };
    for command in commands {
        let mut render: Render = read_generic(context, this)?;
        let state = &mut render.state;
        match command {
            ListCommand::Primitives(command, arrays) => {
                render.enqueue_primitives(context, this, command, &arrays).await?;
                continue;
            }
            ListCommand::Flush => {
                flush(context, this).await?;
                continue;
            }
            ListCommand::Attribute(attribute) => state.attribute = attribute,
            ListCommand::Clip { left, top, right, bottom } => state.clip = ClipRect { left, top, right, bottom },
            ListCommand::Center(center) => {
                state.center_x = center.x;
                state.center_y = center.y;
            }
            ListCommand::Perspective { near, far, angle } => {
                state.projection = ProjectionState {
                    kind: ProjectionKind::PERSPECTIVE,
                    near,
                    far,
                    angle,
                    ..Zeroable::zeroed()
                };
            }
            ListCommand::ParallelSize { width, height } => {
                state.projection = ProjectionState {
                    kind: ProjectionKind::ORTHOGRAPHIC,
                    width,
                    height,
                    ..Zeroable::zeroed()
                };
            }
            ListCommand::AmbientLight(intensity) => render.ambient_light = intensity,
            ListCommand::DirectionLight { direction, intensity } => render.light = Effect::light_vector(direction, intensity),
            ListCommand::TextureIndex(0) | ListCommand::AffineIndex(0) => {}
            ListCommand::TextureIndex(_)
            | ListCommand::AffineIndex(_)
            | ListCommand::ParallelScale { .. }
            | ListCommand::PerspectiveSize { .. }
            | ListCommand::Threshold { .. } => tracing::warn!("Unsupported command list command"),
        }
        write_generic(context, this, render)?;
    }
    Ok(1)
}
