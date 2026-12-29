use alloc::vec;
use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable};
use wipi_types::{
    lgt::wipic::{self as lgt_wipic, LgtGraphicsView, LgtImageHandle, WIPICGraphicsContext, WIPICImage},
    wipic::{WIPICDisplayInfo, WIPICFramebuffer, WIPICIndirectPtr, WIPICWord},
};

use wie_backend::canvas::{Clip, TextAlignment};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, WieError, read_generic, write_generic};
use wie_wipi_c::{
    WIPICContext, WIPICMethodResult,
    api::graphics::{
        FrameBuffer, PixelOperation, copy_rgb_pixels, decode_image_planes, encode_framebuffer, image_buffer, read_polygon_points, read_rgb_pixels,
        read_text,
    },
};

use crate::runtime::globals::{DISPLAY_PROPERTIES_ROOT, GRAPHICS_STATE_ROOT};

const FRAMEBUFFER_DEPTH: u32 = 16;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct LgtGraphicsState {
    physical_width: u32,
    physical_height: u32,
    use_annunciator: u32,
    ptr_screen_wrapper: u32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct LgtDisplayProperties {
    physical_width: u32,
    physical_height: u32,
    use_annunciator: u32,
}

struct ResolvedFramebuffer {
    framebuffer: FrameBuffer,
    public: lgt_wipic::WIPICFramebuffer,
    view: LgtGraphicsView,
}

struct ResolvedContext {
    clip: Clip,
    translation_x: i32,
    translation_y: i32,
    foreground: u32,
    operation: PixelOperation,
}

pub fn init_process_state(core: &mut ArmCore, physical_width: u32, physical_height: u32) -> Result<(u32, u32)> {
    let ptr_state: u32 = read_generic(core, GRAPHICS_STATE_ROOT)?;
    if ptr_state != 0 {
        let state: LgtGraphicsState = read_generic(core, ptr_state)?;
        return Ok((state.physical_width, state.physical_height));
    }

    let properties: LgtDisplayProperties = read_generic(core, DISPLAY_PROPERTIES_ROOT)?;
    let state = LgtGraphicsState {
        physical_width: if properties.physical_width == 0 {
            physical_width
        } else {
            properties.physical_width
        },
        physical_height: if properties.physical_height == 0 {
            physical_height
        } else {
            properties.physical_height
        },
        use_annunciator: properties.use_annunciator,
        ptr_screen_wrapper: 0,
    };
    let ptr_state = Allocator::alloc(core, size_of::<LgtGraphicsState>() as u32)?;
    write_generic(core, ptr_state, state)?;
    write_generic(core, GRAPHICS_STATE_ROOT, ptr_state)?;
    Ok((state.physical_width, state.physical_height))
}

#[derive(Clone, Copy)]
#[repr(u32)]
enum DisplayProperty {
    Width = 0x64,
    Height = 0x65,
    UseAnnunciator = 0x7f,
}

impl TryFrom<u32> for DisplayProperty {
    type Error = ();

    fn try_from(value: u32) -> core::result::Result<Self, Self::Error> {
        match value {
            0x64 => Ok(Self::Width),
            0x65 => Ok(Self::Height),
            0x7f => Ok(Self::UseAnnunciator),
            _ => Err(()),
        }
    }
}

pub async fn set_display_property(core: &mut ArmCore, _: &mut (), ptr_display: u32, property: u32, value: u32, size: u32) -> Result<u32> {
    tracing::debug!("SetDisplayProperty({ptr_display:#x}, {property:#x}, {value}, {size})");

    if size != 0 {
        return Ok(0);
    }
    let Ok(property) = DisplayProperty::try_from(property) else {
        return Ok(0);
    };

    let mut properties: LgtDisplayProperties = read_generic(core, DISPLAY_PROPERTIES_ROOT)?;

    match property {
        DisplayProperty::Width => properties.physical_width = value,
        DisplayProperty::Height => properties.physical_height = value,
        DisplayProperty::UseAnnunciator => properties.use_annunciator = value,
    }
    write_generic(core, DISPLAY_PROPERTIES_ROOT, properties)?;

    Ok(0)
}

pub fn set_use_annunciator(core: &mut ArmCore, value: u32) -> Result<()> {
    let ptr_state: u32 = read_generic(core, GRAPHICS_STATE_ROOT)?;
    let mut state: LgtGraphicsState = read_generic(core, ptr_state)?;
    state.use_annunciator = value;
    write_generic(core, ptr_state, state)
}

fn state(context: &dyn WIPICContext) -> Result<(u32, LgtGraphicsState)> {
    let ptr_state: u32 = read_generic(context, GRAPHICS_STATE_ROOT)?;
    if ptr_state == 0 {
        return Err(WieError::FatalError("LGT graphics state is not initialized".into()));
    }
    Ok((ptr_state, read_generic(context, ptr_state)?))
}

fn annunciator_height(width: u32) -> u32 {
    match width {
        120 => 14,
        176 | 220 => 20,
        240 | 320 | 400 => 24,
        _ => 0,
    }
}

fn application_y(state: &LgtGraphicsState) -> u32 {
    if state.use_annunciator != 0 {
        annunciator_height(state.physical_width)
    } else {
        0
    }
}

fn alloc_record<T: Pod>(context: &mut dyn WIPICContext, value: T) -> Result<WIPICIndirectPtr> {
    let handle = context.alloc(size_of::<T>() as u32)?;
    let address = context.data_ptr(handle)?;
    write_generic(context, address, value)?;
    Ok(handle)
}

fn read_record<T: Pod>(context: &dyn WIPICContext, handle: WIPICIndirectPtr) -> Result<T> {
    let address = context.data_ptr(handle)?;
    read_generic(context, address)
}

fn create_backing(context: &mut dyn WIPICContext, width: u32, height: u32) -> Result<WIPICIndirectPtr> {
    let bpl = width.checked_mul(2).ok_or(WieError::AllocationFailure)?;
    let size = bpl.checked_mul(height).ok_or(WieError::AllocationFailure)?;
    let pixels = context.alloc(size)?;
    let pixels_address = context.data_ptr(pixels)?;
    context.write_bytes(pixels_address, &vec![0; size as usize])?;

    alloc_record(
        context,
        WIPICFramebuffer {
            width,
            height,
            bpl,
            bpp: FRAMEBUFFER_DEPTH,
            buf: pixels,
        },
    )
}

fn create_view(context: &mut dyn WIPICContext, ptr_backing: WIPICIndirectPtr, x: i32, y: i32, width: u32, height: u32) -> Result<WIPICIndirectPtr> {
    alloc_record(
        context,
        LgtGraphicsView {
            ptr_backing: ptr_backing.0,
            x,
            y,
            width,
            height,
        },
    )
}

fn resolve_framebuffer(context: &dyn WIPICContext, handle: WIPICIndirectPtr) -> Result<ResolvedFramebuffer> {
    let public: lgt_wipic::WIPICFramebuffer = read_record(context, handle)?;
    if public.ptr_graphics == 0 {
        return Err(WieError::FatalError(alloc::format!(
            "LGT framebuffer {:#x} has no graphics view",
            handle.0
        )));
    }
    let view: LgtGraphicsView = read_record(context, WIPICIndirectPtr(public.ptr_graphics))?;
    if view.ptr_backing == 0 {
        return Err(WieError::FatalError(alloc::format!(
            "LGT graphics view {:#x} has no backing",
            public.ptr_graphics
        )));
    }
    let backing: WIPICFramebuffer = read_record(context, WIPICIndirectPtr(view.ptr_backing))?;

    Ok(ResolvedFramebuffer {
        framebuffer: FrameBuffer(backing),
        public,
        view,
    })
}

fn resolve_context(context: &dyn WIPICContext, framebuffer: &ResolvedFramebuffer, ptr_context: WIPICWord) -> Result<ResolvedContext> {
    let raw: WIPICGraphicsContext = read_generic(context, ptr_context)?;
    let (_, state) = state(context)?;
    Ok(normalize_context(raw, framebuffer.public, framebuffer.view, state))
}

fn normalize_context(
    raw: WIPICGraphicsContext,
    framebuffer: lgt_wipic::WIPICFramebuffer,
    view: LgtGraphicsView,
    state: LgtGraphicsState,
) -> ResolvedContext {
    let adjust_y = if framebuffer.owned_image == 0 && framebuffer.screen_kind != 1 {
        application_y(&state) as i32
    } else {
        0
    };
    let width = (i64::from(raw.clip_x2) + 1 - i64::from(raw.clip_x1)).clamp(0, u32::MAX as i64) as u32;
    let height = (i64::from(raw.clip_y2) + 1 - i64::from(raw.clip_y1)).clamp(0, u32::MAX as i64) as u32;
    let context_clip = Clip {
        x: raw.clip_x1,
        y: raw.clip_y1.wrapping_add(adjust_y),
        width,
        height,
    };
    let view_clip = Clip {
        x: view.x,
        y: view.y,
        width: view.width,
        height: view.height,
    };

    ResolvedContext {
        clip: context_clip.intersect(&view_clip),
        translation_x: raw.offset_x,
        translation_y: raw.offset_y.wrapping_add(adjust_y),
        foreground: raw.foreground,
        operation: match raw.pixel_op {
            1 if raw.xor_enabled != 0 => PixelOperation::Xor,
            0 => PixelOperation::Alpha(raw.alpha as u8),
            address => PixelOperation::Guest {
                address,
                param: raw.pixel_param,
            },
        },
    }
}

fn read_image(context: &dyn WIPICContext, ptr_image: WIPICIndirectPtr) -> Result<WIPICImage> {
    let image: LgtImageHandle = read_record(context, ptr_image)?;
    if image.ptr_image == 0 {
        return Err(WieError::FatalError("LGT image has no native backing".into()));
    }
    read_record(context, WIPICIndirectPtr(image.ptr_image))
}

pub fn drawing_target(context: &dyn WIPICContext, screen: WIPICIndirectPtr, graphics: WIPICWord) -> Result<(FrameBuffer, Clip, [i32; 2])> {
    let fb = resolve_framebuffer(context, screen)?;
    let gc = resolve_context(context, &fb, graphics)?;
    Ok((fb.framebuffer, gc.clip, [gc.translation_x, gc.translation_y]))
}

pub async fn get_screen_framebuffer(context: &mut dyn WIPICContext, kind: WIPICWord) -> Result<WIPICIndirectPtr> {
    tracing::debug!("MC_grpGetScreenFrameBuffer({kind:#x})");
    if kind != 0 {
        return Err(WieError::FatalError(alloc::format!("Unsupported LGT screen kind {kind}")));
    }

    let slot = screen_framebuffer_slot(context).await?;
    Ok(WIPICIndirectPtr(read_generic(context, slot)?))
}

async fn screen_framebuffer_slot(context: &mut dyn WIPICContext) -> Result<u32> {
    let (ptr_state, mut state) = state(context)?;
    let slot = ptr_state + offset_of!(LgtGraphicsState, ptr_screen_wrapper) as u32;
    if state.ptr_screen_wrapper != 0 {
        return Ok(slot);
    }

    let app_y = application_y(&state);
    let app_height = state.physical_height.checked_sub(app_y).ok_or_else(|| {
        WieError::FatalError(alloc::format!(
            "Invalid LGT display region: {}x{} with annunciator {app_y}",
            state.physical_width,
            state.physical_height
        ))
    })?;
    // The physical LCD backing is Java's screen image, so Java paints and native flushes present the same pixels.
    let shared = context
        .screen_framebuffer()
        .await?
        .ok_or_else(|| WieError::FatalError("LGT screen framebuffer is not shared".into()))?;
    // wie draws no annunciator, so its band stays black instead of showing the Java image's initial white.
    context.write_bytes(shared.buf.0, &vec![0; (app_y * shared.bpl) as usize])?;
    let ptr_backing = alloc_record(context, shared)?;
    let ptr_screen_view = create_view(context, ptr_backing, 0, app_y as i32, state.physical_width, app_height)?;
    let ptr_wrapper = alloc_record(
        context,
        lgt_wipic::WIPICFramebuffer {
            owned_image: 0,
            ptr_graphics: ptr_screen_view.0,
            ptr_image: 0,
            screen_kind: 0,
        },
    )?;

    state.ptr_screen_wrapper = ptr_wrapper.0;
    write_generic(context, ptr_state, state)?;

    Ok(slot)
}

pub async fn create_offscreen_framebuffer(context: &mut dyn WIPICContext, width: i32, height: i32) -> Result<WIPICIndirectPtr> {
    tracing::debug!("MC_grpCreateOffScreenFrameBuffer({width}, {height})");
    if width <= 0 || height <= 0 {
        return Err(WieError::AllocationFailure);
    }

    let ptr_backing = create_backing(context, width as u32, height as u32)?;
    let ptr_view = create_view(context, ptr_backing, 0, 0, width as u32, height as u32)?;
    alloc_record(
        context,
        lgt_wipic::WIPICFramebuffer {
            owned_image: 1,
            ptr_graphics: ptr_view.0,
            ptr_image: ptr_backing.0,
            screen_kind: 0,
        },
    )
}

pub async fn destroy_offscreen_framebuffer(context: &mut dyn WIPICContext, handle: WIPICIndirectPtr) -> Result<()> {
    tracing::debug!("MC_grpDestroyOffScreenFrameBuffer({:#x})", handle.0);

    if handle.0 == 0 {
        return Ok(());
    }

    let public: lgt_wipic::WIPICFramebuffer = read_record(context, handle)?;
    if public.owned_image == 0 || public.ptr_graphics == 0 || public.ptr_image == 0 {
        return Err(WieError::FatalError(alloc::format!("Invalid LGT off-screen framebuffer {:#x}", handle.0)));
    }
    let backing: WIPICFramebuffer = read_record(context, WIPICIndirectPtr(public.ptr_image))?;

    context.free(WIPICIndirectPtr(public.ptr_graphics))?;
    context.free(backing.buf)?;
    context.free(WIPICIndirectPtr(public.ptr_image))?;
    context.free(handle)
}

pub async fn get_framebuffer_pointer(context: &mut dyn WIPICContext, handle: WIPICIndirectPtr) -> Result<WIPICWord> {
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_POINTER({:#x})", handle.0);
    Ok(resolve_framebuffer(context, handle)?.framebuffer.0.buf.0)
}

pub async fn get_framebuffer_width(context: &mut dyn WIPICContext, handle: WIPICIndirectPtr) -> Result<i32> {
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_WIDTH({:#x})", handle.0);
    Ok(resolve_framebuffer(context, handle)?.view.width as i32)
}

pub async fn get_framebuffer_height(context: &mut dyn WIPICContext, handle: WIPICIndirectPtr) -> Result<i32> {
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_HEIGHT({:#x})", handle.0);
    Ok(resolve_framebuffer(context, handle)?.view.height as i32)
}

pub async fn get_framebuffer_bpl(context: &mut dyn WIPICContext, handle: WIPICIndirectPtr) -> Result<i32> {
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_BPL({:#x})", handle.0);
    let resolved = resolve_framebuffer(context, handle)?;
    if resolved.public.owned_image != 0 {
        Ok(0)
    } else {
        Ok(resolved.framebuffer.0.bpl as i32)
    }
}

pub async fn get_framebuffer_bpp(context: &mut dyn WIPICContext, _handle: WIPICIndirectPtr) -> Result<i32> {
    // The native accessor ignores its argument and reads display property 0x6e,
    // property 2.  The application consequently passes a non-framebuffer value
    // here during screen initialization.
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_BPP() -> {FRAMEBUFFER_DEPTH}");
    let (_, state) = state(context)?;
    if state.physical_width == 0 || state.physical_height == 0 {
        return Err(WieError::FatalError("Invalid LGT display dimensions".into()));
    }
    Ok(FRAMEBUFFER_DEPTH as i32)
}

pub async fn init_context(context: &mut dyn WIPICContext, ptr_context: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpInitContext({ptr_context:#x})");
    write_generic(
        context,
        ptr_context,
        WIPICGraphicsContext {
            clip_x1: 0,
            clip_y1: 0,
            clip_x2: 0x7fff,
            clip_y2: 0x7fff,
            foreground: 0,
            background: 0x00ff_ffff,
            alpha: 255,
            pixel_op: 0,
            pixel_param: 255,
            font: 0,
            style: 0,
            xor_enabled: 0,
            offset_x: 0,
            offset_y: 0,
        },
    )
}

pub async fn set_context(context: &mut dyn WIPICContext, ptr_context: WIPICWord, operation: WIPICWord, value: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpSetContext({ptr_context:#x}, {operation}, {value:#x})");
    let mut graphics: WIPICGraphicsContext = read_generic(context, ptr_context)?;
    match operation {
        0 if value != 0 => {
            graphics.clip_x1 = read_generic(context, value)?;
            graphics.clip_y1 = read_generic(context, value + 4)?;
            graphics.clip_x2 = read_generic::<i32, _>(context, value + 8)?.wrapping_sub(1);
            graphics.clip_y2 = read_generic::<i32, _>(context, value + 12)?.wrapping_sub(1);
        }
        1 => graphics.foreground = value,
        2 => graphics.background = value,
        3 => {}
        4 if value <= 255 => {
            graphics.alpha = value;
            graphics.pixel_op = 0;
            graphics.pixel_param = value;
            graphics.xor_enabled = 0;
        }
        5 => {
            graphics.pixel_op = value;
            graphics.xor_enabled = 0;
            if value == 0 {
                graphics.alpha = 255;
            }
        }
        6 => graphics.pixel_param = value,
        7 => graphics.font = value,
        8 => graphics.style = value,
        9 if value == 0 => {
            graphics.alpha = 255;
            graphics.pixel_op = 0;
            graphics.xor_enabled = 0;
        }
        9 => {
            graphics.alpha = 0;
            graphics.pixel_op = 1;
            graphics.xor_enabled = 1;
        }
        10 if value != 0 => {
            graphics.offset_x = read_generic(context, value)?;
            graphics.offset_y = read_generic(context, value + 4)?;
        }
        _ => {}
    }
    write_generic(context, ptr_context, graphics)
}

pub async fn get_context(context: &mut dyn WIPICContext, ptr_context: WIPICWord, operation: WIPICWord, output: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpGetContext({ptr_context:#x}, {operation}, {output:#x})");
    let graphics: WIPICGraphicsContext = read_generic(context, ptr_context)?;
    match operation {
        0 => write_generic(
            context,
            output,
            [
                graphics.clip_x1,
                graphics.clip_y1,
                graphics.clip_x2.wrapping_add(1),
                graphics.clip_y2.wrapping_add(1),
            ],
        ),
        1 => write_generic(context, output, graphics.foreground),
        2 => write_generic(context, output, graphics.background),
        4 => write_generic(context, output, graphics.alpha),
        5 => write_generic(context, output, graphics.pixel_op),
        6 => write_generic(context, output, graphics.pixel_param),
        7 => write_generic(context, output, graphics.font),
        8 => write_generic(context, output, graphics.style),
        9 => write_generic(context, output, graphics.xor_enabled),
        10 => write_generic(context, output, [graphics.offset_x, graphics.offset_y]),
        _ => Ok(()),
    }
}

pub async fn put_pixel(context: &mut dyn WIPICContext, dst: WIPICIndirectPtr, x: i32, y: i32, ptr_graphics: WIPICWord) -> Result<()> {
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let color = resolved.framebuffer.pixel_to_color(graphics.foreground);
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.put_pixel(
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                color,
                graphics.clip,
            )
        })
        .await
}

pub async fn fill_rect(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let color = resolved.framebuffer.pixel_to_color(graphics.foreground);
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.fill_rect(
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                width as u32,
                height as u32,
                color,
                graphics.clip,
            )
        })
        .await
}

pub async fn draw_line(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let color = resolved.framebuffer.pixel_to_color(graphics.foreground);
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.draw_line(
                x1.wrapping_add(graphics.translation_x),
                y1.wrapping_add(graphics.translation_y),
                x2.wrapping_add(graphics.translation_x),
                y2.wrapping_add(graphics.translation_y),
                color,
                graphics.clip,
            )
        })
        .await
}

pub async fn draw_polygon(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x_points: WIPICWord,
    y_points: WIPICWord,
    n_points: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    tracing::debug!(
        "MC_grpDrawPolygon({:#x}, {x_points:#x}, {y_points:#x}, {n_points}, {ptr_graphics:#x})",
        dst.0
    );
    if n_points < 2 {
        return Ok(());
    }

    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let color = resolved.framebuffer.pixel_to_color(graphics.foreground);
    let points = read_polygon_points(context, x_points, y_points, n_points, |x, y| {
        (x.wrapping_add(graphics.translation_x), y.wrapping_add(graphics.translation_y))
    })?;
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.draw_polygon(&points, color, graphics.clip)
        })
        .await
}

pub async fn fill_polygon(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x_points: WIPICWord,
    y_points: WIPICWord,
    n_points: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    tracing::debug!(
        "MC_grpFillPolygon({:#x}, {x_points:#x}, {y_points:#x}, {n_points}, {ptr_graphics:#x})",
        dst.0
    );
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let color = resolved.framebuffer.pixel_to_color(graphics.foreground);
    let points = read_polygon_points(context, x_points, y_points, n_points, |x, y| {
        (x.wrapping_add(graphics.translation_x), y.wrapping_add(graphics.translation_y))
    })?;
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.fill_polygon(&points, color, graphics.clip)
        })
        .await
}

pub async fn draw_rect(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let color = resolved.framebuffer.pixel_to_color(graphics.foreground);
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.draw_rect(
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                width.saturating_sub(1) as u32,
                height.saturating_sub(1) as u32,
                color,
                graphics.clip,
            )
        })
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn draw_arc(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    start_angle: i32,
    end_angle: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let color = resolved.framebuffer.pixel_to_color(graphics.foreground);
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.draw_arc(
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                width.saturating_sub(1) as u32,
                height.saturating_sub(1) as u32,
                start_angle,
                end_angle.wrapping_sub(start_angle),
                color,
                graphics.clip,
            )
        })
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn fill_arc(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    start_angle: i32,
    end_angle: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let color = resolved.framebuffer.pixel_to_color(graphics.foreground);
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.fill_arc(
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                width as u32,
                height as u32,
                start_angle,
                end_angle.wrapping_sub(start_angle),
                color,
                graphics.clip,
            )
        })
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn draw_image(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    ptr_image: WIPICIndirectPtr,
    source_x: i32,
    source_y: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    tracing::debug!(
        "MC_grpDrawImage({:#x}, {x}, {y}, {width}, {height}, {:#x}, {source_x}, {source_y}, {ptr_graphics:#x})",
        dst.0,
        ptr_image.0
    );
    if width <= 0 || height <= 0 || ptr_image.0 == 0 {
        return Ok(());
    }
    let image = read_image(context, ptr_image)?;
    let source = image_buffer(context, image.img, image.mask)?;
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.draw(
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                width as u32,
                height as u32,
                &*source,
                source_x,
                source_y,
                graphics.clip,
            )
        })
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_frame_buffer(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    source: WIPICIndirectPtr,
    source_x: i32,
    source_y: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let source = resolve_framebuffer(context, source)?.framebuffer.image(context)?;
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.draw(
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                width as u32,
                height as u32,
                &*source,
                source_x,
                source_y,
                graphics.clip,
            )
        })
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_area(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    source_x: i32,
    source_y: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let resolved = resolve_framebuffer(context, dst)?;
    let source = resolved.framebuffer.image(context)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.draw(
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                width as u32,
                height as u32,
                &*source,
                source_x.wrapping_add(graphics.translation_x),
                source_y.wrapping_add(graphics.translation_y),
                graphics.clip,
            )
        })
        .await
}

pub async fn draw_string(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    ptr_string: WIPICWord,
    length: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    let Some(string) = read_text(context, ptr_string, length)? else {
        return Ok(());
    };
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let color = resolved.framebuffer.pixel_to_color(graphics.foreground);
    // LGT titles pass the top of the text cell rather than the baseline the WIPI specification describes.
    let font = context.system().platform().font().clone();
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.draw_text(
                &font,
                &string,
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                TextAlignment::Left,
                color,
                graphics.clip,
            )
        })
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn get_rgb_pixels(
    context: &mut dyn WIPICContext,
    source: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    destination: WIPICWord,
    destination_bpl: i32,
) -> Result<()> {
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let image = resolve_framebuffer(context, source)?.framebuffer.image(context)?;
    copy_rgb_pixels(context, &*image, x, y, width, height, destination, destination_bpl)
}

#[allow(clippy::too_many_arguments)]
pub async fn set_rgb_pixels(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    source: WIPICWord,
    source_bpl: i32,
    ptr_graphics: WIPICWord,
) -> Result<()> {
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let resolved = resolve_framebuffer(context, dst)?;
    let graphics = resolve_context(context, &resolved, ptr_graphics)?;
    let Some(pixels) = read_rgb_pixels(context, width, height, source, source_bpl)? else {
        return Ok(());
    };
    resolved
        .framebuffer
        .draw(context, graphics.operation, move |canvas| {
            canvas.draw(
                x.wrapping_add(graphics.translation_x),
                y.wrapping_add(graphics.translation_y),
                width as u32,
                height as u32,
                &pixels,
                0,
                0,
                graphics.clip,
            )
        })
        .await
}

pub async fn flush_lcd(
    context: &mut dyn WIPICContext,
    kind: WIPICWord,
    source: WIPICIndirectPtr,
    x: WIPICWord,
    y: WIPICWord,
    width: WIPICWord,
    height: WIPICWord,
) -> Result<()> {
    tracing::debug!("MC_grpFlushLcd({kind}, {:#x}, {x}, {y}, {width}, {height})", source.0);
    if kind != 0 {
        return Err(WieError::FatalError(alloc::format!("Unsupported LGT display kind {kind}")));
    }
    let slot = screen_framebuffer_slot(context).await?;
    let screen = resolve_framebuffer(context, WIPICIndirectPtr(read_generic(context, slot)?))?;
    let resolved = resolve_framebuffer(context, source)?;
    if resolved.view.ptr_backing != screen.view.ptr_backing {
        // Off-screen contents reach the LCD through its backing at the application area origin.
        let image = resolved.framebuffer.image(context)?;
        let clip = Clip {
            x: screen.view.x,
            y: screen.view.y,
            width: screen.view.width,
            height: screen.view.height,
        };
        let mut canvas = screen.framebuffer.canvas(context)?;
        canvas.draw(
            screen.view.x + x as i32,
            screen.view.y + y as i32,
            width,
            height,
            &*image,
            resolved.view.x + x as i32,
            resolved.view.y + y as i32,
            clip,
        );
        canvas.flush()?;
    }
    let image = screen.framebuffer.image(context)?;
    context.system().platform().screen().paint(&*image);
    Ok(())
}

pub async fn get_display_info(context: &mut dyn WIPICContext, kind: WIPICWord, output: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("MC_grpGetDisplayInfo({kind}, {output:#x})");
    if kind != 0 {
        return Err(WieError::FatalError(alloc::format!("Unsupported LGT display kind {kind}")));
    }
    let (_, state) = state(context)?;
    let height = state
        .physical_height
        .checked_sub(application_y(&state))
        .ok_or_else(|| WieError::FatalError("Invalid LGT logical display height".into()))?;
    write_generic(
        context,
        output,
        WIPICDisplayInfo {
            bpp: FRAMEBUFFER_DEPTH,
            depth: FRAMEBUFFER_DEPTH,
            width: state.physical_width,
            height,
            bpl: state.physical_width * 2,
            color_type: 1,
            red_mask: 0xf800,
            green_mask: 0x07e0,
            blue_mask: 0x001f,
        },
    )?;
    Ok(1)
}

pub async fn encode_image(
    context: &mut dyn WIPICContext,
    source: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    length: WIPICWord,
) -> Result<WIPICWord> {
    tracing::debug!("MC_grpEncodeImage({:#x}, {x}, {y}, {width}, {height}, {length:#x})", source.0);
    let framebuffer = resolve_framebuffer(context, source)?.framebuffer;
    encode_framebuffer(context, &framebuffer, x, y, width, height, length)
}

pub async fn create_image(
    context: &mut dyn WIPICContext,
    output: WIPICWord,
    encoded_data: WIPICIndirectPtr,
    offset: WIPICWord,
    length: WIPICWord,
) -> WIPICMethodResult<WIPICWord> {
    tracing::debug!("MC_grpCreateImage({output:#x}, {:#x}, {offset}, {length})", encoded_data.0);
    write_generic(context, output, WIPICIndirectPtr(0))?;
    let (img, mask) = decode_image_planes(context, encoded_data, offset, length)?;
    let backing = WIPICImage {
        img,
        mask,
        loop_count: 0,
        delay: 0,
        animated: 0,
        buf: encoded_data,
        offset,
        current: 0,
        len: length,
    };
    let width = backing.img.width;
    let height = backing.img.height;
    let ptr_backing = alloc_record(context, backing)?;
    let ptr_view = create_view(context, ptr_backing, 0, 0, width, height)?;
    let ptr_framebuffer = alloc_record(
        context,
        lgt_wipic::WIPICFramebuffer {
            owned_image: 1,
            ptr_graphics: ptr_view.0,
            ptr_image: ptr_backing.0,
            screen_kind: 0,
        },
    )?;
    let public = alloc_record(
        context,
        LgtImageHandle {
            ptr_image: ptr_backing.0,
            ptr_framebuffer: ptr_framebuffer.0,
        },
    )?;
    write_generic(context, output, public)?;
    Ok(1)
}

pub async fn destroy_image(context: &mut dyn WIPICContext, ptr_image: WIPICIndirectPtr) -> Result<()> {
    tracing::debug!("MC_grpDestroyImage({:#x})", ptr_image.0);
    if ptr_image.0 == 0 {
        return Ok(());
    }
    let image: LgtImageHandle = read_record(context, ptr_image)?;
    let backing: WIPICImage = read_record(context, WIPICIndirectPtr(image.ptr_image))?;
    if backing.mask.buf.0 != 0 {
        context.free(backing.mask.buf)?;
    }
    destroy_offscreen_framebuffer(context, WIPICIndirectPtr(image.ptr_framebuffer)).await?;
    context.free(ptr_image)
}

pub async fn get_image_framebuffer(context: &mut dyn WIPICContext, ptr_image: WIPICIndirectPtr) -> Result<WIPICIndirectPtr> {
    Ok(WIPICIndirectPtr(read_record::<LgtImageHandle>(context, ptr_image)?.ptr_framebuffer))
}

pub async fn get_image_property(context: &mut dyn WIPICContext, ptr_image: WIPICIndirectPtr, property: i32) -> Result<i32> {
    tracing::debug!("MC_grpGetImageProperty({:#x}, {property})", ptr_image.0);
    let backing = read_image(context, ptr_image)?;
    Ok(match property {
        4 => backing.img.width as i32,
        5 => backing.img.height as i32,
        _ => 0,
    })
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc, vec};
    use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use futures::FutureExt;
    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::{
        DefaultTaskRunner, System,
        canvas::{Rgb565Pixel, VecImageBuffer, encode_bmp},
    };
    use wie_core_arm::{Allocator, ArmCore};
    use wie_midp::classes::javax::microedition::lcdui::Display;
    use wie_util::{ByteWrite, Result, read_generic, write_generic};
    use wie_wipi_c::{WIPICContext, WIPICMethodError};
    use wipi_types::wipic::{WIPICDisplayInfo, WIPICError, WIPICIndirectPtr};

    use super::{
        DISPLAY_PROPERTIES_ROOT, GRAPHICS_STATE_ROOT, LgtDisplayProperties, LgtGraphicsState, LgtGraphicsView, LgtImageHandle, WIPICGraphicsContext,
        WIPICImage, create_image, create_offscreen_framebuffer, destroy_image, destroy_offscreen_framebuffer, draw_image, draw_string, flush_lcd,
        get_context, get_display_info, get_framebuffer_bpl, get_framebuffer_height, get_framebuffer_pointer, get_image_framebuffer,
        get_screen_framebuffer, init_context, init_process_state, lgt_wipic, normalize_context, set_context, set_display_property,
        set_use_annunciator,
    };
    use crate::runtime::{
        LgtJvmSupport, SVC_CATEGORY_WIPIC,
        svc_ids::WIPICSvcId,
        wipi_c::{context::LgtWIPICContext, register_wipic_svc_handler},
    };

    #[test]
    fn destroying_an_image_releases_its_guest_allocations() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(wie_backend::Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            init_process_state(&mut core, 240, 320).unwrap();
            let mut context = LgtWIPICContext::new(core.clone(), system, jvm);
            let mut bmp = [0u8; 66];
            bmp[..2].copy_from_slice(b"BM");
            for (offset, value) in [(2, 66u32), (10, 62), (14, 40), (18, 2), (22, 1), (34, 4), (46, 2), (50, 0x100)] {
                bmp[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
            bmp[6] = 1;
            bmp[26] = 1;
            bmp[28] = 8;
            bmp[54..62].copy_from_slice(&[255, 0, 255, 0, 0, 0, 255, 0]);
            bmp[62..66].copy_from_slice(&[0, 1, 0, 0]);
            let encoded = context.alloc(bmp.len() as u32).unwrap();
            context.write_bytes(encoded.0, &bmp).unwrap();
            let output = context.alloc_raw(4).unwrap();
            assert!(matches!(create_image(&mut context, output, encoded, 0, bmp.len() as u32).await, Ok(1)));
            let image: WIPICIndirectPtr = read_generic(&context, output).unwrap();
            let public: LgtImageHandle = read_generic(&context, image.0).unwrap();
            let framebuffer: lgt_wipic::WIPICFramebuffer = read_generic(&context, public.ptr_framebuffer).unwrap();
            let backing: WIPICImage = read_generic(&context, public.ptr_image).unwrap();
            assert_eq!((backing.img.bpp, backing.img.bpl), (16, 4));
            let native = get_image_framebuffer(&mut context, image).await.unwrap();
            let pixels = get_framebuffer_pointer(&mut context, native).await.unwrap();
            assert_eq!(read_generic::<[u16; 2], _>(&context, pixels).unwrap(), [0xf81f, 0xf800]);
            let allocations = [
                image.0,
                public.ptr_framebuffer,
                framebuffer.ptr_graphics,
                public.ptr_image,
                backing.img.buf.0,
                backing.mask.buf.0,
            ]
            .map(|address| (address - 4, read_generic::<u32, _>(&context, address - 4).unwrap() + 4));
            for (address, size) in allocations {
                assert!(Allocator::is_allocated(&core, address, size).unwrap());
            }

            let destination = create_offscreen_framebuffer(&mut context, 2, 1).await.unwrap();
            let destination_pixels = get_framebuffer_pointer(&mut context, destination).await.unwrap();
            let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32).unwrap();
            init_context(&mut context, graphics).await.unwrap();
            for pixel in [0xf800u16, 0x001f] {
                write_generic(&mut context, pixels + 2, pixel).unwrap();
                write_generic(&mut context, destination_pixels, [0x07e0u16; 2]).unwrap();
                draw_image(&mut context, destination, 0, 0, 2, 1, image, 0, 0, graphics).await.unwrap();
                assert_eq!(read_generic::<[u16; 2], _>(&context, destination_pixels).unwrap(), [0x07e0, pixel]);
            }

            destroy_image(&mut context, image).await.unwrap();
            destroy_offscreen_framebuffer(&mut context, WIPICIndirectPtr(0)).await.unwrap();

            for (address, size) in allocations {
                assert!(!Allocator::is_allocated(&core, address, size).unwrap());
            }
            assert!(Allocator::is_allocated(&core, encoded.0 - 4, bmp.len() as u32 + 4).unwrap());
            Ok(())
        })
    }

    #[test]
    fn image_length_may_exceed_its_buffer() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(wie_backend::Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            init_process_state(&mut core, 240, 320).unwrap();
            let mut context = LgtWIPICContext::new(core, system, jvm);
            let source = VecImageBuffer::<Rgb565Pixel>::from_raw(2, 1, vec![0xf800, 0x001f]);
            let bmp = encode_bmp(&source, 0, 0, 2, 1).unwrap();
            let encoded = context.alloc(bmp.len() as u32).unwrap();
            context.write_bytes(encoded.0, &bmp).unwrap();
            let output = context.alloc_raw(4).unwrap();

            assert!(matches!(create_image(&mut context, output, encoded, 0, 0x100_0000).await, Ok(1)));

            let image: WIPICIndirectPtr = read_generic(&context, output).unwrap();
            let framebuffer = get_image_framebuffer(&mut context, image).await.unwrap();
            let pixels = get_framebuffer_pointer(&mut context, framebuffer).await.unwrap();
            assert_eq!(read_generic::<[u16; 2], _>(&context, pixels).unwrap(), [0xf800, 0x001f]);
            Ok(())
        })
    }

    #[test]
    fn undecodable_image_data_is_a_bad_format() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(wie_backend::Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            init_process_state(&mut core, 240, 320).unwrap();
            let mut context = LgtWIPICContext::new(core, system, jvm);
            let encoded = context.alloc(4).unwrap();
            let output = context.alloc_raw(4).unwrap();
            write_generic(&mut context, output, 1u32).unwrap();

            assert!(matches!(
                create_image(&mut context, output, encoded, 0, 0).await,
                Err(WIPICMethodError::Code(WIPICError::BadFormat))
            ));

            assert_eq!(read_generic::<u32, _>(&context, output).unwrap(), 0);
            Ok(())
        })
    }

    #[test]
    fn strings_are_positioned_at_the_top_of_the_text_cell() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(wie_backend::Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            init_process_state(&mut core, 240, 320).unwrap();
            let mut context = LgtWIPICContext::new(core, system, jvm);
            let destination = create_offscreen_framebuffer(&mut context, 32, 32).await.unwrap();
            let pixels = get_framebuffer_pointer(&mut context, destination).await.unwrap();
            write_generic(&mut context, pixels, [[0u16; 32]; 32]).unwrap();
            let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32).unwrap();
            init_context(&mut context, graphics).await.unwrap();
            set_context(&mut context, graphics, 1, 0xffff).await.unwrap();
            let text = context.alloc_raw(3).unwrap();
            context.write_bytes(text, &[0xb0, 0xa1, 0]).unwrap();
            draw_string(&mut context, destination, 2, 16, text, -1, graphics).await.unwrap();

            let rows: [[u16; 32]; 32] = read_generic(&context, pixels).unwrap();
            assert!(rows[..16].iter().all(|row| row.iter().all(|&pixel| pixel == 0)));
            assert!(rows[16..].iter().any(|row| row.iter().any(|&pixel| pixel != 0)));
            Ok(())
        })
    }

    #[test]
    fn alpha_selection_blends_the_lgt_framebuffer() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(wie_backend::Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            init_process_state(&mut core, 240, 320).unwrap();
            register_wipic_svc_handler(&mut core, &system, &jvm).unwrap();
            let mut registers = core.save_context();
            registers.sp = Allocator::alloc(&mut core, 0x100).unwrap() + 0x100;
            core.restore_context(&registers);
            let mut context = LgtWIPICContext::new(core.clone(), system, jvm);
            let dst = create_offscreen_framebuffer(&mut context, 3, 3).await.unwrap();
            let pixels = get_framebuffer_pointer(&mut context, dst).await.unwrap();
            let gc = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32).unwrap();
            init_context(&mut context, gc).await.unwrap();
            write_generic(&mut context, pixels, [0xffffu16; 9]).unwrap();
            set_context(&mut context, gc, 5, 0x2001).await.unwrap();
            set_context(&mut context, gc, 4, 170).await.unwrap();
            let raw: WIPICGraphicsContext = read_generic(&context, gc).unwrap();
            assert_eq!((raw.pixel_op, raw.pixel_param), (0, 170));
            let x = context.alloc_raw(size_of::<[i32; 3]>() as u32).unwrap();
            let y = context.alloc_raw(size_of::<[i32; 3]>() as u32).unwrap();
            write_generic(&mut context, x, [0i32, 2, 2]).unwrap();
            write_generic(&mut context, y, [0i32, 0, 2]).unwrap();
            let polygon = core.make_svc_stub(SVC_CATEGORY_WIPIC, 0xefu32).unwrap();
            core.run_function::<()>(polygon, &[dst.0, x, y, 3, gc]).await.unwrap();
            assert_eq!(
                read_generic::<[[u16; 3]; 3], _>(&context, pixels).unwrap(),
                [[0x52aa, 0x52aa, 0x52aa], [0xffff, 0x52aa, 0x52aa], [0xffff, 0xffff, 0x52aa]],
            );
            Ok(())
        })
    }

    #[test]
    fn filled_polygons_and_encoded_images_use_the_lgt_framebuffer() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(wie_backend::Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            init_process_state(&mut core, 240, 320).unwrap();
            register_wipic_svc_handler(&mut core, &system, &jvm).unwrap();
            let mut registers = core.save_context();
            registers.sp = Allocator::alloc(&mut core, 0x100).unwrap() + 0x100;
            core.restore_context(&registers);
            let mut context = LgtWIPICContext::new(core.clone(), system, jvm);
            let dst = create_offscreen_framebuffer(&mut context, 4, 4).await.unwrap();
            let pixels = get_framebuffer_pointer(&mut context, dst).await.unwrap();
            let gc = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32).unwrap();
            init_context(&mut context, gc).await.unwrap();
            set_context(&mut context, gc, 1, 0xf800).await.unwrap();
            let x = context.alloc_raw(size_of::<[i32; 3]>() as u32).unwrap();
            let y = context.alloc_raw(size_of::<[i32; 3]>() as u32).unwrap();
            write_generic(&mut context, x, [0i32, 4, 0]).unwrap();
            write_generic(&mut context, y, [0i32, 0, 4]).unwrap();
            let fill = core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FillPolygon as u32).unwrap();
            core.run_function::<()>(fill, &[dst.0, x, y, 3, gc]).await.unwrap();
            let filled: [[u16; 4]; 4] = read_generic(&context, pixels).unwrap();
            assert_eq!((filled[1][1], filled[3][3]), (0xf800, 0));

            let ptr_length = context.alloc_raw(size_of::<u32>() as u32).unwrap();
            let encode = core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::EncodeImage as u32).unwrap();
            let encoded: u32 = core.run_function(encode, &[dst.0, 0, 0, 4, 4, ptr_length]).await.unwrap();
            let output = context.alloc_raw(size_of::<WIPICIndirectPtr>() as u32).unwrap();
            let length: u32 = read_generic(&context, ptr_length).unwrap();
            assert!(matches!(
                create_image(&mut context, output, WIPICIndirectPtr(encoded), 0, length).await,
                Ok(1)
            ));
            let image: WIPICIndirectPtr = read_generic(&context, output).unwrap();
            let framebuffer = get_image_framebuffer(&mut context, image).await.unwrap();
            let pixels = get_framebuffer_pointer(&mut context, framebuffer).await.unwrap();
            assert_eq!(read_generic::<[[u16; 4]; 4], _>(&context, pixels).unwrap(), filled);
            Ok(())
        })
    }

    #[test]
    fn framebuffer_copy_calls_the_operation_in_the_lgt_record() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(wie_backend::Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            init_process_state(&mut core, 240, 320).unwrap();
            let mut registers = core.save_context();
            registers.sp = Allocator::alloc(&mut core, 0x100).unwrap() + 0x100;
            core.restore_context(&registers);
            // Thumb: return (destination - source) ^ (param >> 16).
            core.load(&[0x40, 0x1a, 0x12, 0x0c, 0x50, 0x40, 0x70, 0x47], 0x2000, 0x1000).unwrap();
            let mut context = LgtWIPICContext::new(core, system, jvm);
            let dst = create_offscreen_framebuffer(&mut context, 2, 1).await.unwrap();
            let pixels = get_framebuffer_pointer(&mut context, dst).await.unwrap();
            write_generic(&mut context, pixels, [0x1234u16, 0xabcd]).unwrap();
            let gc = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32).unwrap();
            init_context(&mut context, gc).await.unwrap();
            let mut raw: WIPICGraphicsContext = read_generic(&context, gc).unwrap();
            raw.pixel_op = 0x2001;
            raw.pixel_param = 0xbeef0000;
            write_generic(&mut context, gc, raw).unwrap();
            super::copy_area(&mut context, dst, 1, 0, 1, 1, 0, 0, gc).await.unwrap();
            assert_eq!(
                read_generic::<[u16; 2], _>(&context, pixels).unwrap(),
                [0x1234, (0xabcd - 0x1234) ^ 0xbeef]
            );
            Ok(())
        })
    }

    #[test]
    fn context_queries_write_values_and_exclusive_clip_bounds() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(wie_backend::Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut context = LgtWIPICContext::new(core, system, jvm);
            let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32).unwrap();
            let buffer = context.alloc_raw(20).unwrap();
            init_context(&mut context, graphics).await.unwrap();

            for (operation, value) in [(1, 0xf800), (2, 0x07e0), (4, 128), (5, 2), (6, 42), (7, 12), (8, 1), (9, 1)] {
                set_context(&mut context, graphics, operation, value).await.unwrap();
                write_generic(&mut context, buffer, [u32::MAX; 5]).unwrap();
                get_context(&mut context, graphics, operation, buffer).await.unwrap();
                assert_eq!(
                    read_generic::<[u32; 5], _>(&context, buffer).unwrap(),
                    [value, u32::MAX, u32::MAX, u32::MAX, u32::MAX]
                );
            }
            write_generic(&mut context, buffer, [-3i32, 2, 27, 41, 123]).unwrap();
            set_context(&mut context, graphics, 0, buffer).await.unwrap();
            write_generic(&mut context, buffer, [123i32; 5]).unwrap();
            get_context(&mut context, graphics, 0, buffer).await.unwrap();
            assert_eq!(read_generic::<[i32; 5], _>(&context, buffer).unwrap(), [-3, 2, 27, 41, 123]);

            write_generic(&mut context, buffer, [-5i32, 7, 123, 123, 123]).unwrap();
            set_context(&mut context, graphics, 10, buffer).await.unwrap();
            write_generic(&mut context, buffer, [123i32; 5]).unwrap();
            get_context(&mut context, graphics, 10, buffer).await.unwrap();
            assert_eq!(read_generic::<[i32; 5], _>(&context, buffer).unwrap(), [-5, 7, 123, 123, 123]);
            Ok(())
        })
    }

    #[test]
    fn display_properties_update_physical_display_state() -> Result<()> {
        let mut core = ArmCore::new(wie_backend::Options::default())?;
        Allocator::init(&mut core)?;

        set_display_property(&mut core, &mut (), 0, 0x64, 240, 0).now_or_never().unwrap()?;
        set_display_property(&mut core, &mut (), 0, 0x65, 320, 0).now_or_never().unwrap()?;
        let properties: LgtDisplayProperties = read_generic(&core, DISPLAY_PROPERTIES_ROOT)?;
        assert_eq!(properties.physical_width, 240);
        init_process_state(&mut core, 176, 220)?;

        let ptr_state: u32 = read_generic(&core, GRAPHICS_STATE_ROOT)?;
        let state: LgtGraphicsState = read_generic(&core, ptr_state)?;
        assert_eq!(state.physical_width, 240);
        assert_eq!(state.physical_height, 320);

        init_process_state(&mut core, 128, 160)?;
        let ptr_state_after: u32 = read_generic(&core, GRAPHICS_STATE_ROOT)?;
        let state_after: LgtGraphicsState = read_generic(&core, ptr_state_after)?;
        assert_eq!(ptr_state_after, ptr_state);
        assert_eq!(state_after.physical_width, 240);
        assert_eq!(state_after.physical_height, 320);

        Ok(())
    }

    #[test]
    fn screen_backing_is_the_presented_physical_display() -> Result<()> {
        for (use_annunciator, app_y) in [(1, 24u32), (0, 0)] {
            let presented = Arc::new(AtomicUsize::new(0));
            let observed = presented.clone();
            let platform = TestPlatform::with_paint_handler(move |image| {
                observed.fetch_add(1, Ordering::Relaxed);
                assert_eq!((image.width(), image.height()), (240, 320));
                // The flushed off-screen pixel lands at the application origin below the annunciator band.
                let pixel = image.get_pixel(20, app_y as i32 + 1);
                assert_eq!((pixel.r, pixel.g, pixel.b), (0, 255, 0));
                if app_y != 0 {
                    let band = image.get_pixel(0, app_y as i32 - 1);
                    assert_eq!((band.r, band.g, band.b), (0, 0, 0));
                }
            });
            let system = System::new(Box::new(platform), "", "", DefaultTaskRunner);
            system.platform().screen().resize(240, 320)?;
            let done = Arc::new(AtomicBool::new(false));
            let completed = done.clone();
            let task_system = system.clone();
            system.spawn(async move || {
                let mut core = ArmCore::new(wie_backend::Options::default())?;
                Allocator::init(&mut core)?;
                init_process_state(&mut core, 240, 320)?;
                set_use_annunciator(&mut core, use_annunciator)?;
                let mut registers = core.save_context();
                registers.sp = Allocator::alloc(&mut core, 0x100)? + 0x100;
                core.restore_context(&registers);
                let jvm = LgtJvmSupport::init(&mut core, &task_system, None, &[]).await?;
                register_wipic_svc_handler(&mut core, &task_system, &jvm)?;
                let mut context = LgtWIPICContext::new(core.clone(), task_system, jvm.clone());
                let info = context.alloc_raw(size_of::<WIPICDisplayInfo>() as u32)?;
                get_display_info(&mut context, 0, info).await?;
                let before: WIPICDisplayInfo = read_generic(&context, info)?;
                assert_eq!(before.height, 320 - app_y);

                let screen = get_screen_framebuffer(&mut context, 0).await?;
                let height = get_framebuffer_height(&mut context, screen).await? as u32;
                let bpl = get_framebuffer_bpl(&mut context, screen).await? as u32;
                let pixels = get_framebuffer_pointer(&mut context, screen).await?;
                assert_eq!(height, before.height);
                get_display_info(&mut context, 0, info).await?;
                assert_eq!(read_generic::<WIPICDisplayInfo, _>(&context, info)?.height, height);
                // The screen pixels are the elements of Java's screen image.
                let shared = Display::screen_buffer::<Rgb565Pixel>(&jvm).await.unwrap();
                assert_eq!(LgtJvmSupport::array_elements_raw(&**shared.pixels), pixels);

                let following = context.alloc(1024)?;
                context.write_bytes(pixels + app_y * bpl, &vec![0x5a; (height * bpl) as usize])?;
                // A full native draw must leave the next heap allocation intact.
                context.free(following)?;

                // A text widget at (0, 0) paints below the annunciator in the physical framebuffer.
                let mut svc = async |id: u32, args: &[u32]| {
                    let method = core.make_svc_stub(SVC_CATEGORY_WIPIC, id).unwrap();
                    core.run_function::<u32>(method, args).await.unwrap()
                };
                let app = svc(0x320, &[]).await;
                context.write_bytes(info, b"TextComponent\0")?;
                let class = svc(0x321, &[info]).await;
                let cc = svc(0x322, &[app, class]).await;
                let gc = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
                init_context(&mut context, gc).await?;
                svc(0x329, &[cc, 0, 0, 10, 10, 3]).await;
                svc(0x330, &[cc, 0xff0000]).await;
                svc(0x325, &[cc, gc]).await;
                assert_eq!(read_generic::<u16, _>(&context, pixels + app_y * bpl)?, 0xf800);
                svc(0x323, &[cc]).await;

                let offscreen = create_offscreen_framebuffer(&mut context, 32, 4).await?;
                let offscreen_pixels = get_framebuffer_pointer(&mut context, offscreen).await?;
                write_generic(&mut context, offscreen_pixels + (32 + 20) * 2, 0x07e0u16)?;
                flush_lcd(&mut context, 0, offscreen, 20, 1, 1, 1).await?;
                let row = pixels + (app_y + 1) * bpl;
                assert_eq!(read_generic::<u16, _>(&context, row + 20 * 2)?, 0x07e0);
                assert_eq!(read_generic::<u16, _>(&context, row + 21 * 2)?, 0x5a5a);
                completed.store(true, Ordering::Relaxed);
                Ok(())
            });
            while !done.load(Ordering::Relaxed) {
                system.tick()?;
            }
            assert_eq!(presented.load(Ordering::Relaxed), 1);
        }
        Ok(())
    }

    #[test]
    fn context_normalization_applies_lgt_view_and_annunciator_coordinates() {
        let state = LgtGraphicsState {
            physical_width: 240,
            physical_height: 320,
            use_annunciator: 1,
            ptr_screen_wrapper: 0,
        };
        let framebuffer = lgt_wipic::WIPICFramebuffer {
            owned_image: 0,
            ptr_graphics: 0,
            ptr_image: 0,
            screen_kind: 0,
        };
        let view = LgtGraphicsView {
            ptr_backing: 0,
            x: 0,
            y: 24,
            width: 240,
            height: 296,
        };
        let raw = WIPICGraphicsContext {
            clip_x1: 10,
            clip_y1: 2,
            clip_x2: 29,
            clip_y2: 11,
            foreground: 0xf800,
            background: 0,
            alpha: 255,
            pixel_op: 0,
            pixel_param: 0,
            font: 0,
            style: 0,
            xor_enabled: 0,
            offset_x: 3,
            offset_y: 4,
        };

        let normalized = normalize_context(raw, framebuffer, view, state);

        assert_eq!(normalized.clip.x, 10);
        assert_eq!(normalized.clip.y, 26);
        assert_eq!(normalized.clip.width, 20);
        assert_eq!(normalized.clip.height, 10);
        assert_eq!(normalized.translation_x, 3);
        assert_eq!(normalized.translation_y, 28);
        assert_eq!(normalized.foreground, 0xf800);
    }
}
