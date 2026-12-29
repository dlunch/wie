use alloc::{boxed::Box, string::String, vec, vec::Vec};

mod framebuffer;
mod grp_context;
mod image;

pub use framebuffer::{FrameBuffer, PixelOperation, PixelOrder};
pub use image::{decode_image_planes, image_buffer};

use core::mem::size_of;

use wie_backend::{
    Event,
    canvas::{ArgbPixel, Clip, Color, FONT_SIZE, Image, PixelType, Rgb8Pixel, Rgb565Pixel, TextAlignment, VecImageBuffer, encode_bmp, string_width},
};
use wie_util::{Result, WieError, read_generic, read_null_terminated_string_bytes, write_generic, write_null_terminated_string_bytes};

use wipi_types::wipic::{WIPICDisplayInfo, WIPICError, WIPICFramebuffer, WIPICGraphicsContext, WIPICImage, WIPICIndirectPtr, WIPICWord};

use crate::{
    WIPICMethodResult,
    context::WIPICContext,
    globals::{CLONE_FRAMEBUFFER_PTR, SCREEN_FRAMEBUFFER_PTR},
};

use self::grp_context::WIPICGraphicsContextIdx;

const CONTEXT_CLIP_MASK: u32 = 1;
const CONTEXT_OFFSET_MASK: u32 = 1 << 1;
// WIE uses two free mask bits for the selected operation: a zeroed context draws normally,
// whereas explicitly selecting alpha 0 leaves the destination untouched.
const CONTEXT_XOR_MASK: u32 = 1 << 2;
const CONTEXT_ALPHA_MASK: u32 = 1 << 3;
// Set once a transparent pixel is selected, so a zeroed context still draws black source pixels.
const CONTEXT_TRANS_PIXEL_MASK: u32 = 1 << 4;
const FRAMEBUFFER_DEPTH: u32 = 16; // XXX hardcode to 16bpp as some apps require a 16bpp framebuffer

pub async fn fill_polygon(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x_points: WIPICWord,
    y_points: WIPICWord,
    n_points: i32,
    pgc: WIPICWord,
) -> Result<()> {
    tracing::debug!("MC_grpFillPolygon({:#x}, {x_points:#x}, {y_points:#x}, {n_points}, {pgc:#x})", dst.0);

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, pgc)?;
    let points = read_polygon_points(context, x_points, y_points, n_points, |x, y| context_position(&gctx, x, y).into())?;
    let clip = context_clip(&gctx, &framebuffer);

    let color = framebuffer.pixel_to_color(gctx.fgpxl);
    framebuffer
        .draw(context, &gctx, move |canvas| canvas.fill_polygon(&points, color, clip))
        .await
}

pub async fn get_screen_framebuffer(context: &mut dyn WIPICContext, a0: WIPICWord) -> Result<WIPICIndirectPtr> {
    tracing::debug!("MC_grpGetScreenFrameBuffer({a0:#x})");

    screen_framebuffer(context).await
}

pub async fn set_clone_screen_framebuffer(context: &mut dyn WIPICContext, screen: u32, ptr_framebuffer: u32) -> WIPICMethodResult<i32> {
    tracing::debug!("OEMC_grpSetCloneScreenFrameBuffer({screen}, {ptr_framebuffer:#x})");
    if screen != 0 || ptr_framebuffer == 0 {
        return Err(WIPICError::Invalid.into());
    }
    let mut clone_framebuffer = read_generic::<u32, _>(context, CLONE_FRAMEBUFFER_PTR)?;
    if clone_framebuffer == 0 {
        let source = screen_framebuffer(context).await?;
        let record: WIPICFramebuffer = read_generic(context, context.data_ptr(source)?)?;
        let image = FrameBuffer(record).image(context)?;
        let result = FrameBuffer::from_image(context, &*image).and_then(|framebuffer| framebuffer.into_handle(context));
        clone_framebuffer = match result {
            Ok(handle) => handle.0,
            Err(WieError::AllocationFailure) => return Err(WIPICError::NoMemory.into()),
            Err(error) => return Err(error.into()),
        };
        write_generic(context, CLONE_FRAMEBUFFER_PTR, clone_framebuffer)?;
    }
    write_generic(context, ptr_framebuffer, clone_framebuffer)?;
    Ok(0)
}

async fn screen_framebuffer(context: &mut dyn WIPICContext) -> Result<WIPICIndirectPtr> {
    let framebuffer_ptr: u32 = read_generic(context, SCREEN_FRAMEBUFFER_PTR)?;
    if framebuffer_ptr != 0 {
        return Ok(WIPICIndirectPtr(framebuffer_ptr));
    }

    // Resolving the backing can yield during display initialization. Check the guest slot afterwards.
    let shared = context.screen_framebuffer().await?;
    let framebuffer_ptr: u32 = read_generic(context, SCREEN_FRAMEBUFFER_PTR)?;
    if framebuffer_ptr != 0 {
        return Ok(WIPICIndirectPtr(framebuffer_ptr));
    }

    let framebuffer = if let Some(shared) = shared {
        FrameBuffer(shared)
    } else {
        let (width, height) = {
            let platform = context.system().platform();
            let screen = platform.screen();
            (screen.width(), screen.height())
        };
        FrameBuffer::new(context, width, height, FRAMEBUFFER_DEPTH)?
    };

    let memory = framebuffer.into_handle(context)?;
    write_generic(context, SCREEN_FRAMEBUFFER_PTR, memory.0)?;

    Ok(memory)
}

pub async fn init_context(context: &mut dyn WIPICContext, p_grp_ctx: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpInitContext({p_grp_ctx:#x})");

    let grp_ctx = WIPICGraphicsContext::default();
    write_generic(context, p_grp_ctx, grp_ctx)?;
    Ok(())
}

pub async fn set_context(context: &mut dyn WIPICContext, p_grp_ctx: WIPICWord, op: WIPICGraphicsContextIdx, pv: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpSetContext({p_grp_ctx:#x}, {op:?}, {pv:#x})");

    let mut grp_ctx: WIPICGraphicsContext = read_generic(context, p_grp_ctx)?;
    match op {
        WIPICGraphicsContextIdx::ClipIdx => {
            // MC_GRP_CONTEXT_CLIP_MASK is cleared when clipping is disabled.
            if pv == 0 {
                grp_ctx.mask &= !CONTEXT_CLIP_MASK;
            } else {
                grp_ctx.clip = read_generic(context, pv)?;
                grp_ctx.mask |= CONTEXT_CLIP_MASK;
            }
        }
        WIPICGraphicsContextIdx::FgPixelIdx => {
            grp_ctx.fgpxl = pv as _;
        }
        WIPICGraphicsContextIdx::BgPixelIdx => {
            grp_ctx.bgpxl = pv as _;
        }
        WIPICGraphicsContextIdx::TransPixelIdx => {
            grp_ctx.transpxl = pv as _;
            grp_ctx.mask |= CONTEXT_TRANS_PIXEL_MASK;
        }
        WIPICGraphicsContextIdx::AlphaIdx => {
            grp_ctx.alpha = pv as _;
            grp_ctx.param1 = pv;
            grp_ctx.pixel_op_func_ptr = 0;
            grp_ctx.mask = (grp_ctx.mask & !CONTEXT_XOR_MASK) | CONTEXT_ALPHA_MASK;
        }
        WIPICGraphicsContextIdx::XorModeIdx => {
            grp_ctx.pixel_op_func_ptr = 0;
            grp_ctx.mask &= !(CONTEXT_ALPHA_MASK | CONTEXT_XOR_MASK);
            if pv == 1 {
                grp_ctx.mask |= CONTEXT_XOR_MASK;
            }
        }
        WIPICGraphicsContextIdx::PixelopIdx => {
            grp_ctx.pixel_op_func_ptr = pv;
            grp_ctx.mask &= !(CONTEXT_ALPHA_MASK | CONTEXT_XOR_MASK);
        }
        WIPICGraphicsContextIdx::PixelParam1Idx => {
            grp_ctx.param1 = pv;
        }
        WIPICGraphicsContextIdx::FontIdx => {
            grp_ctx.font = pv;
        }
        WIPICGraphicsContextIdx::StyleIdx => {
            grp_ctx.style = pv;
        }
        WIPICGraphicsContextIdx::OffsetIdx => {
            if pv == 0 {
                grp_ctx.offset = [0, 0];
                grp_ctx.mask &= !CONTEXT_OFFSET_MASK;
            } else {
                grp_ctx.offset = read_generic(context, pv)?;
                grp_ctx.mask |= CONTEXT_OFFSET_MASK;
            }
        }
        _ => {
            tracing::warn!("MC_grpSetContext({p_grp_ctx:#x}, {op:?}, {pv:#x}): ignoring invalid op");
        }
    }
    write_generic(context, p_grp_ctx, grp_ctx)?;

    Ok(())
}

pub async fn get_context(context: &mut dyn WIPICContext, p_grp_ctx: WIPICWord, op: WIPICGraphicsContextIdx, pv: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpGetContext({p_grp_ctx:#x}, {op:?}, {pv:#x})");

    let grp_ctx: WIPICGraphicsContext = read_generic(context, p_grp_ctx)?;
    match op {
        WIPICGraphicsContextIdx::ClipIdx => write_generic(context, pv, grp_ctx.clip)?,
        WIPICGraphicsContextIdx::FgPixelIdx => write_generic(context, pv, grp_ctx.fgpxl)?,
        WIPICGraphicsContextIdx::BgPixelIdx => write_generic(context, pv, grp_ctx.bgpxl)?,
        WIPICGraphicsContextIdx::TransPixelIdx => write_generic(context, pv, grp_ctx.transpxl)?,
        WIPICGraphicsContextIdx::AlphaIdx => write_generic(context, pv, grp_ctx.alpha)?,
        WIPICGraphicsContextIdx::XorModeIdx => write_generic(context, pv, u32::from(grp_ctx.mask & CONTEXT_XOR_MASK != 0))?,
        WIPICGraphicsContextIdx::PixelopIdx => write_generic(context, pv, grp_ctx.pixel_op_func_ptr)?,
        WIPICGraphicsContextIdx::PixelParam1Idx => write_generic(context, pv, grp_ctx.param1)?,
        WIPICGraphicsContextIdx::FontIdx => write_generic(context, pv, grp_ctx.font)?,
        WIPICGraphicsContextIdx::StyleIdx => write_generic(context, pv, grp_ctx.style)?,
        WIPICGraphicsContextIdx::OffsetIdx => write_generic(context, pv, grp_ctx.offset)?,
        _ => tracing::warn!("MC_grpGetContext({p_grp_ctx:#x}, {op:?}, {pv:#x}): ignoring invalid op"),
    }

    Ok(())
}

pub async fn put_pixel(context: &mut dyn WIPICContext, dst_fb: WIPICIndirectPtr, x: i32, y: i32, p_gctx: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpPutPixel({:#x}, {x}, {y}, {p_gctx:?})", dst_fb.0);

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst_fb)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, p_gctx)?;

    let color = framebuffer.pixel_to_color(gctx.fgpxl);
    let [x, y] = context_position(&gctx, x, y);
    let clip = context_clip(&gctx, &framebuffer);
    framebuffer.draw(context, &gctx, move |canvas| canvas.put_pixel(x, y, color, clip)).await
}

pub async fn fill_rect(context: &mut dyn WIPICContext, dst_fb: WIPICIndirectPtr, x: i32, y: i32, w: i32, h: i32, p_gctx: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpFillRect({:#x}, {x}, {y}, {w}, {h}, {p_gctx:#x})", dst_fb.0);

    if w <= 0 || h <= 0 {
        return Ok(());
    }

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst_fb)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, p_gctx)?;
    let [x, y] = context_position(&gctx, x, y);
    let clip = context_clip(&gctx, &framebuffer);

    let color = framebuffer.pixel_to_color(gctx.fgpxl);
    framebuffer
        .draw(context, &gctx, move |canvas| canvas.fill_rect(x, y, w as u32, h as u32, color, clip))
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn draw_arc(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    start_angle: i32,
    arc_angle: i32,
    p_gctx: WIPICWord,
) -> Result<()> {
    tracing::debug!("MC_grpDrawArc({:#x}, {x}, {y}, {w}, {h}, {start_angle}, {arc_angle}, {p_gctx:#x})", dst.0);

    if w <= 0 || h <= 0 {
        return Ok(());
    }

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, p_gctx)?;
    let [x, y] = context_position(&gctx, x, y);
    let clip = context_clip(&gctx, &framebuffer);

    let color = framebuffer.pixel_to_color(gctx.fgpxl);
    framebuffer
        .draw(context, &gctx, move |canvas| {
            canvas.draw_arc(x, y, w as u32, h as u32, start_angle, arc_angle, color, clip)
        })
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn fill_arc(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    start_angle: i32,
    arc_angle: i32,
    p_gctx: WIPICWord,
) -> Result<()> {
    tracing::debug!("MC_grpFillArc({:#x}, {x}, {y}, {w}, {h}, {start_angle}, {arc_angle}, {p_gctx:#x})", dst.0);

    if w <= 0 || h <= 0 {
        return Ok(());
    }

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, p_gctx)?;
    let [x, y] = context_position(&gctx, x, y);
    let clip = context_clip(&gctx, &framebuffer);

    let color = framebuffer.pixel_to_color(gctx.fgpxl);
    framebuffer
        .draw(context, &gctx, move |canvas| {
            canvas.fill_arc(x, y, w as u32, h as u32, start_angle, arc_angle, color, clip)
        })
        .await
}

pub async fn create_image(
    context: &mut dyn WIPICContext,
    ptr_image: WIPICWord,
    image_data: WIPICIndirectPtr,
    offset: u32,
    len: u32,
) -> WIPICMethodResult<WIPICWord> {
    tracing::debug!("MC_grpCreateImage({ptr_image:#x}, {:#x}, {offset}, {len})", image_data.0);

    write_generic(context, ptr_image, WIPICIndirectPtr(0))?;
    let (img, mask) = decode_image_planes(context, image_data, offset, len)?;
    let image = WIPICImage {
        img: FrameBuffer(img).into_handle(context)?,
        mask: if mask.buf.0 == 0 {
            WIPICIndirectPtr(0)
        } else {
            FrameBuffer(mask).into_handle(context)?
        },
        loop_count: 0,
        delay: 0,
        animated: 0,
        buf: image_data,
        offset: offset as i32,
        current: 0,
        len: len as i32,
    };
    let memory = context.alloc(size_of::<WIPICImage>() as WIPICWord)?;
    write_generic(context, context.data_ptr(memory)?, image)?;
    write_generic(context, ptr_image, memory)?;

    Ok(1) // MC_GRP_IMAGE_DONE
}

pub async fn encode_image(
    context: &mut dyn WIPICContext,
    source: WIPICIndirectPtr,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    length: WIPICWord,
) -> Result<u32> {
    tracing::debug!("MC_grpEncodeImage({:#x}, {x}, {y}, {width}, {height}, {length:#x})", source.0);
    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(source)?)?);
    encode_framebuffer(context, &framebuffer, x, y, width, height, length)
}

/// Encodes a framebuffer region into a new guest buffer and returns its handle; 0 when the region is outside the framebuffer.
pub fn encode_framebuffer(
    context: &mut dyn WIPICContext,
    framebuffer: &FrameBuffer,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    length: WIPICWord,
) -> Result<u32> {
    write_generic(context, length, 0u32)?;
    if x < 0
        || y < 0
        || width <= 0
        || height <= 0
        || i64::from(x) + i64::from(width) > i64::from(framebuffer.0.width)
        || i64::from(y) + i64::from(height) > i64::from(framebuffer.0.height)
    {
        return Ok(0);
    }

    let encoded = encode_bmp(&*framebuffer.image(context)?, x, y, width as _, height as _)?;
    let buffer = context.alloc(encoded.len() as u32)?;
    context.write_bytes(context.data_ptr(buffer)?, &encoded)?;
    write_generic(context, length, encoded.len() as u32)?;
    Ok(buffer.0)
}

pub async fn destroy_image(context: &mut dyn WIPICContext, image: WIPICIndirectPtr) -> Result<()> {
    tracing::debug!("MC_grpDestroyImage({:#x})", image.0);

    if image.0 == 0 {
        return Ok(());
    }

    let backing: WIPICImage = read_generic(context, context.data_ptr(image)?)?;
    for handle in [backing.img, backing.mask] {
        if handle.0 != 0 {
            let framebuffer: WIPICFramebuffer = read_generic(context, context.data_ptr(handle)?)?;
            context.free(framebuffer.buf)?;
            context.free(handle)?;
        }
    }
    context.free(image)?;

    Ok(())
}

pub fn context_position(gctx: &WIPICGraphicsContext, x: i32, y: i32) -> [i32; 2] {
    if gctx.mask & CONTEXT_OFFSET_MASK == 0 {
        return [x, y];
    }
    [x.wrapping_add(gctx.offset[0]), y.wrapping_add(gctx.offset[1])]
}

pub fn context_clip(gctx: &WIPICGraphicsContext, framebuffer: &FrameBuffer) -> Clip {
    let bounds = Clip {
        x: 0,
        y: 0,
        width: framebuffer.0.width,
        height: framebuffer.0.height,
    };
    if gctx.mask & CONTEXT_CLIP_MASK == 0 {
        return bounds;
    }
    let [left, top, right, bottom] = gctx.clip;
    Clip {
        x: left,
        y: top,
        width: right.saturating_sub(left).max(0) as u32,
        height: bottom.saturating_sub(top).max(0) as u32,
    }
    .intersect(&bounds)
}

#[allow(clippy::too_many_arguments)]
pub async fn draw_image(
    context: &mut dyn WIPICContext,
    framebuffer: WIPICIndirectPtr,
    dx: i32,
    dy: i32,
    w: i32,
    h: i32,
    image: WIPICIndirectPtr,
    sx: i32,
    sy: i32,
    graphics_context: WIPICWord,
) -> Result<()> {
    tracing::debug!(
        "MC_grpDrawImage({:#x}, {dx}, {dy}, {w}, {h}, {:#x}, {sx}, {sy}, {graphics_context:#x})",
        framebuffer.0,
        image.0
    );

    if image.0 == 0 {
        return Ok(());
    }

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(framebuffer)?)?);
    let image: WIPICImage = read_generic(context, context.data_ptr(image)?)?;
    let gctx: WIPICGraphicsContext = read_generic(context, graphics_context)?;

    let img = read_generic(context, context.data_ptr(image.img)?)?;
    let mask = if image.mask.0 == 0 {
        FrameBuffer::empty().0
    } else {
        read_generic(context, context.data_ptr(image.mask)?)?
    };
    let src_image = transparent_pixel_image(&gctx, &FrameBuffer(img), image_buffer(context, img, mask)?);
    let [dx, dy] = context_position(&gctx, dx, dy);
    let clip = context_clip(&gctx, &framebuffer);

    framebuffer
        .draw(context, &gctx, move |canvas| {
            canvas.draw(dx, dy, w as u32, h as u32, &*src_image, sx, sy, clip)
        })
        .await
}

pub async fn flush_lcd(
    context: &mut dyn WIPICContext,
    i: WIPICWord,
    framebuffer: WIPICIndirectPtr,
    x: WIPICWord,
    y: WIPICWord,
    w: WIPICWord,
    h: WIPICWord,
) -> Result<()> {
    tracing::debug!("MC_grpFlushLcd({i:#x}, {:#x}, {x:#x}, {y:#x}, {w:#x}, {h:#x})", framebuffer.0);

    // The screen framebuffer is the LCD output buffer that Java paints also present, so flushed contents must land in it.
    let screen = screen_framebuffer(context).await?;
    let screen_framebuffer = FrameBuffer(read_generic(context, context.data_ptr(screen)?)?);
    if framebuffer.0 != screen.0 {
        let source = FrameBuffer(read_generic(context, context.data_ptr(framebuffer)?)?).image(context)?;
        let clip = Clip {
            x: 0,
            y: 0,
            width: screen_framebuffer.0.width,
            height: screen_framebuffer.0.height,
        };
        let mut canvas = screen_framebuffer.canvas(context)?;
        canvas.draw(x as _, y as _, w, h, &*source, x as _, y as _, clip);
        canvas.flush()?;
    }

    let image = screen_framebuffer.image(context)?;
    context.system().platform().screen().paint(&*image);

    Ok(())
}

pub async fn get_pixel_from_rgb(_context: &mut dyn WIPICContext, r: i32, g: i32, b: i32) -> Result<WIPICWord> {
    tracing::debug!("MC_grpGetPixelFromRGB({r:#x}, {g:#x}, {b:#x})");
    if (r > 0xff) || (g > 0xff) | (b > 0xff) {
        tracing::debug!("MC_grpGetPixelFromRGB({r:#x}, {g:#x}, {b:#x}): value clipped to 8 bits");
    }

    let color = Rgb565Pixel::from_color(Color {
        a: 0xff,
        r: r as u8,
        g: g as u8,
        b: b as u8,
    });

    Ok(color as WIPICWord)
}

pub async fn get_rgb_from_pixel(context: &mut dyn WIPICContext, pixel: i32, r: WIPICWord, g: WIPICWord, b: WIPICWord) -> Result<i32> {
    tracing::debug!("MC_grpGetRGBFromPixel({pixel}, {r:#x}, {g:#x}, {b:#x})");

    let color = Rgb565Pixel::to_color(pixel as u16);

    write_generic(context, r, color.r as i32)?;
    write_generic(context, g, color.g as i32)?;
    write_generic(context, b, color.b as i32)?;

    Ok(pixel)
}

pub async fn get_display_info(context: &mut dyn WIPICContext, reserved: WIPICWord, out_ptr: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("MC_grpGetDisplayInfo({reserved:#x}, {out_ptr:#x})");

    assert_eq!(reserved, 0);

    let platform = context.system().platform();
    let screen = platform.screen();

    let info = WIPICDisplayInfo {
        bpp: FRAMEBUFFER_DEPTH,
        depth: 16,
        width: screen.width(),
        height: screen.height(),
        bpl: 2 * screen.width(),
        color_type: 1, // 1==MC_GRP_DIRECT_COLOR_TYPE
        red_mask: 0xf800,
        green_mask: 0x7e0,
        blue_mask: 0x1f,
    };

    write_generic(context, out_ptr, info)?;
    Ok(1)
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_area(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    dx: i32,
    dy: i32,
    w: i32,
    h: i32,
    x: i32,
    y: i32,
    pgc: WIPICWord,
) -> Result<()> {
    tracing::debug!("MC_grpCopyArea({:#x}, {dx}, {dy}, {w}, {h}, {x}, {y}, {pgc:#x})", dst.0);

    if w < 0 || h < 0 {
        tracing::warn!("Skipping negative dimension");

        return Ok(());
    }

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);

    let gctx: WIPICGraphicsContext = read_generic(context, pgc)?;
    let [dx, dy] = context_position(&gctx, dx, dy);
    let [x, y] = context_position(&gctx, x, y);
    let clip = context_clip(&gctx, &framebuffer);

    let area = Clip {
        x,
        y,
        width: w as u32,
        height: h as u32,
    };
    framebuffer.copy_from(context, &framebuffer, (dx, dy), area, clip, &gctx).await
}

pub async fn create_offscreen_framebuffer(context: &mut dyn WIPICContext, w: i32, h: i32) -> Result<WIPICIndirectPtr> {
    tracing::debug!("MC_grpCreateOffScreenFrameBuffer({w}, {h})");

    let framebuffer = FrameBuffer::new(context, w as _, h as _, FRAMEBUFFER_DEPTH)?;

    framebuffer.into_handle(context)
}

pub async fn destroy_offscreen_framebuffer(context: &mut dyn WIPICContext, framebuffer: WIPICIndirectPtr) -> Result<()> {
    tracing::debug!("MC_grpDestroyOffScreenFrameBuffer({:#x})", framebuffer.0);

    if framebuffer.0 == 0 || framebuffer.0 == read_generic::<u32, _>(context, SCREEN_FRAMEBUFFER_PTR)? {
        return Ok(());
    }

    let record: WIPICFramebuffer = read_generic(context, context.data_ptr(framebuffer)?)?;
    context.free(record.buf)?;
    context.free(framebuffer)
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_frame_buffer(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    dx: i32,
    dy: i32,
    w: i32,
    h: i32,
    src: WIPICIndirectPtr,
    sx: i32,
    sy: i32,
    pgc: WIPICWord,
) -> Result<()> {
    tracing::debug!(
        "MC_grpCopyFrameBuffer({:#x}, {dx}, {dy}, {w}, {h}, {:#x}, {sx}, {sy}, {pgc:#x})",
        dst.0,
        src.0
    );

    let src_framebuffer = FrameBuffer(read_generic(context, context.data_ptr(src)?)?);
    let dst_framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);

    let gctx: WIPICGraphicsContext = read_generic(context, pgc)?;
    let [dx, dy] = context_position(&gctx, dx, dy);
    let clip = context_clip(&gctx, &dst_framebuffer);

    let area = Clip {
        x: sx,
        y: sy,
        width: w as u32,
        height: h as u32,
    };
    if gctx.mask & CONTEXT_TRANS_PIXEL_MASK != 0 {
        let image = transparent_pixel_image(&gctx, &src_framebuffer, src_framebuffer.image(context)?);
        return dst_framebuffer
            .draw(context, &gctx, move |canvas| {
                canvas.draw(dx, dy, area.width, area.height, &*image, sx, sy, clip)
            })
            .await;
    }
    dst_framebuffer.copy_from(context, &src_framebuffer, (dx, dy), area, clip, &gctx).await
}

// The transparent pixel is a value in the source's pixel format; matching source pixels are not drawn.
fn transparent_pixel_image(gctx: &WIPICGraphicsContext, source: &FrameBuffer, image: Box<dyn Image>) -> Box<dyn Image> {
    if gctx.mask & CONTEXT_TRANS_PIXEL_MASK == 0 {
        return image;
    }

    let key = source.pixel_to_color(gctx.transpxl);
    let colors = image
        .colors()
        .into_iter()
        .map(|mut color| {
            if (color.r, color.g, color.b) == (key.r, key.g, key.b) {
                color.a = 0;
            }
            ArgbPixel::from_color(color)
        })
        .collect();
    Box::new(VecImageBuffer::<ArgbPixel>::from_raw(image.width(), image.height(), colors))
}

pub async fn get_font(_: &mut dyn WIPICContext, face: i32, size: i32, style: i32) -> Result<i32> {
    tracing::warn!("stub MC_grpGetFont({face}, {size}, {style})");

    Ok(0)
}

pub async fn get_font_ex(_: &mut dyn WIPICContext, font_name: WIPICWord, size: i32, style: i32) -> Result<i32> {
    tracing::warn!("stub OEMC_grpGetFontEx({font_name:#x}, {size}, {style})");

    Ok(0)
}

pub async fn get_font_lists(context: &mut dyn WIPICContext, font_name_list: WIPICWord, font_name_list_size: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("OEMC_grpGetFontLists({font_name_list:#x}, {font_name_list_size})");

    let font_names = encoding_rs::EUC_KR.encode("굴림").0;
    if font_name_list_size < font_names.len() as i32 + 1 {
        return Err(WIPICError::InsufficientBufferSize.into());
    }
    write_null_terminated_string_bytes(context, font_name_list, &font_names)?;

    Ok(0)
}

pub async fn get_font_height(_: &mut dyn WIPICContext, font: i32) -> Result<i32> {
    tracing::warn!("stub MC_grpGetFontHeight({font})");

    Ok(12)
}

pub async fn get_font_ascent(_: &mut dyn WIPICContext, font: i32) -> Result<i32> {
    tracing::warn!("stub MC_grpGetFontAscent({font})");

    Ok(10)
}

pub async fn get_font_descent(_: &mut dyn WIPICContext, font: i32) -> Result<i32> {
    tracing::warn!("stub MC_grpGetFontDescent({font})");

    Ok(2)
}

pub async fn get_string_width(context: &mut dyn WIPICContext, font: i32, ptr_string: WIPICWord, length: i32) -> Result<i32> {
    tracing::debug!("MC_grpGetStringWidth({font}, {ptr_string:#x}, {length})");

    if ptr_string == 0 {
        return Ok(0);
    }

    // A length that ends on the lead byte of a two-byte character measures the whole character. Titles that wrap text by
    // measuring one more byte at a time rely on this to break lines between characters.
    let mut length = length;
    if length > 0 {
        let mut bytes = vec![0; length as usize];
        context.read_bytes(ptr_string, &mut bytes)?;
        let mut end = 0;
        while end < bytes.len() {
            end += if (0x81..=0xfe).contains(&bytes[end]) { 2 } else { 1 };
        }
        length = end as i32;
    }

    let Some(string) = read_text(context, ptr_string, length)? else {
        return Ok(0);
    };
    Ok(string_width(context.system().platform().font(), &string, FONT_SIZE) as i32)
}

pub async fn draw_string(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    ptr_string: WIPICWord,
    length: i32,
    pgc: WIPICWord,
) -> Result<()> {
    tracing::debug!("MC_grpDrawString({:#x}, {x}, {y}, {ptr_string:#x}, {length}, {pgc:#x})", dst.0);

    let Some(string) = read_text(context, ptr_string, length)? else {
        return Ok(());
    };

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, pgc)?;

    let [x, y] = context_position(&gctx, x, y);
    let clip = context_clip(&gctx, &framebuffer);

    let color = framebuffer.pixel_to_color(gctx.fgpxl);
    let font = context.system().platform().font().clone();
    // WIPI supplies a baseline; the canvas places the baseline the fixed font size below the cell top.
    let y = y.wrapping_sub(FONT_SIZE as i32);
    framebuffer
        .draw(context, &gctx, move |canvas| {
            canvas.draw_text(&font, &string, x, y, TextAlignment::Left, color, clip)
        })
        .await
}

pub async fn repaint(context: &mut dyn WIPICContext, lcd: i32, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
    tracing::debug!("MC_grpRepaint({lcd}, {x}, {y}, {width}, {height})");

    context.system().event_queue().push(Event::Repaint);

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn get_rgb_pixels(
    context: &mut dyn WIPICContext,
    src: WIPICIndirectPtr,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    pd: WIPICWord,
    ipl: i32,
) -> Result<()> {
    tracing::debug!("MC_grpGetRGBPixels({:#x}, {x}, {y}, {w}, {h}, {pd:#x}, {ipl})", src.0);
    if w <= 0 || h <= 0 {
        return Ok(());
    }
    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(src)?)?);
    let image = framebuffer.image(context)?;
    copy_rgb_pixels(context, &*image, x, y, w, h, pd, ipl)
}

#[allow(clippy::too_many_arguments)]
pub async fn set_rgb_pixels(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    psrc: WIPICWord,
    ibpl: i32,
    pgc: WIPICWord,
) -> Result<()> {
    tracing::debug!("MC_grpSetRGBPixels({:#x}, {x}, {y}, {w}, {h}, {psrc:#x}, {ibpl}, {pgc:#x})", dst.0);
    if w <= 0 || h <= 0 {
        return Ok(());
    }

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, pgc)?;
    let [x, y] = context_position(&gctx, x, y);
    let clip = context_clip(&gctx, &framebuffer);
    let Some(pixels) = read_rgb_pixels(context, w, h, psrc, ibpl)? else {
        return Ok(());
    };
    framebuffer
        .draw(context, &gctx, move |canvas| canvas.draw(x, y, w as u32, h as u32, &pixels, 0, 0, clip))
        .await
}

/// Reads a guest string of `length` bytes, or up to its NUL when `length` is -1; `None` for a null pointer or other negative lengths.
pub fn read_text(context: &dyn WIPICContext, address: u32, length: i32) -> Result<Option<String>> {
    if address == 0 {
        return Ok(None);
    }

    let bytes = if length == -1 {
        read_null_terminated_string_bytes(context, address)?
    } else if length >= 0 {
        let mut bytes = vec![0; length as usize];
        context.read_bytes(address, &mut bytes)?;
        bytes
    } else {
        return Ok(None);
    };

    Ok(Some(encoding_rs::EUC_KR.decode(&bytes).0.into_owned()))
}

// RGB pixel rows hold one little-endian 0x00RRGGBB word per pixel, `stride` bytes apart.
fn rgb_row_bytes(width: i32, stride: i32) -> Option<usize> {
    if width <= 0 || stride <= 0 {
        return None;
    }
    let row_bytes = (width as usize).checked_mul(4)?;
    (stride as usize >= row_bytes).then_some(row_bytes)
}

fn rgb_row_address(base: u32, row: i32, stride: i32) -> Result<u32> {
    (row as u32)
        .checked_mul(stride as u32)
        .and_then(|offset| base.checked_add(offset))
        .ok_or(WieError::AllocationFailure)
}

/// Copies a region of `image` into guest RGB pixel rows; pixels outside the image are written as zero.
#[allow(clippy::too_many_arguments)]
pub fn copy_rgb_pixels(
    context: &mut dyn WIPICContext,
    image: &dyn Image,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    destination: u32,
    destination_bpl: i32,
) -> Result<()> {
    let Some(row_bytes) = rgb_row_bytes(width, destination_bpl) else {
        return Ok(());
    };
    let mut row = vec![0; row_bytes];
    for row_index in 0..height {
        for column in 0..width {
            let (source_x, source_y) = (x.wrapping_add(column), y.wrapping_add(row_index));
            let color = if source_x < 0 || source_y < 0 || source_x >= image.width() as i32 || source_y >= image.height() as i32 {
                Color { a: 0, r: 0, g: 0, b: 0 }
            } else {
                image.get_pixel(source_x, source_y)
            };
            let offset = column as usize * 4;
            row[offset..offset + 4].copy_from_slice(&Rgb8Pixel::from_color(color).to_le_bytes());
        }
        context.write_bytes(rgb_row_address(destination, row_index, destination_bpl)?, &row)?;
    }
    Ok(())
}

/// Reads guest RGB pixel rows into an image; `None` when the size or stride cannot describe the rows.
pub fn read_rgb_pixels(
    context: &dyn WIPICContext,
    width: i32,
    height: i32,
    source: u32,
    source_bpl: i32,
) -> Result<Option<VecImageBuffer<Rgb8Pixel>>> {
    let Some(row_bytes) = rgb_row_bytes(width, source_bpl) else {
        return Ok(None);
    };
    let mut row = vec![0; row_bytes];
    let mut pixels = Vec::with_capacity(width as usize * height.max(0) as usize);
    for row_index in 0..height {
        context.read_bytes(rgb_row_address(source, row_index, source_bpl)?, &mut row)?;
        pixels.extend(row.as_chunks::<4>().0.iter().map(|bytes| u32::from_le_bytes(*bytes)));
    }
    Ok(Some(VecImageBuffer::from_raw(width as u32, height as u32, pixels)))
}

pub async fn get_image_framebuffer(context: &mut dyn WIPICContext, image: WIPICIndirectPtr) -> Result<WIPICIndirectPtr> {
    tracing::debug!("MC_grpGetImageFrameBuffer({:#x})", image.0);

    let image: WIPICImage = read_generic(context, context.data_ptr(image)?)?;
    Ok(image.img)
}

pub async fn get_image_property(context: &mut dyn WIPICContext, image: WIPICIndirectPtr, property: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_grpGetImageProperty({:#x}, {property})", image.0);

    // Apps read the size of an image without checking whether loading it left a null handle.
    if image.0 == 0 {
        return Err(WIPICError::Invalid.into());
    }

    let image: WIPICImage = read_generic(context, context.data_ptr(image)?)?;

    let framebuffer: WIPICFramebuffer = read_generic(context, context.data_ptr(image.img)?)?;
    Ok(match property {
        4 => framebuffer.width as _,
        5 => framebuffer.height as _,
        _ => {
            tracing::warn!("unknown property {property}");
            0
        }
    })
}

pub async fn draw_rect(context: &mut dyn WIPICContext, dst: WIPICIndirectPtr, x: i32, y: i32, w: i32, h: i32, pgc: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpDrawRect({:#x}, {x}, {y}, {w}, {h}, {pgc:#x})", dst.0);

    if w <= 0 || h <= 0 {
        return Ok(());
    }

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, pgc)?;
    let [x, y] = context_position(&gctx, x, y);
    let clip = context_clip(&gctx, &framebuffer);

    let color = framebuffer.pixel_to_color(gctx.fgpxl);
    framebuffer
        .draw(context, &gctx, move |canvas| canvas.draw_rect(x, y, w as u32, h as u32, color, clip))
        .await
}

pub async fn draw_line(context: &mut dyn WIPICContext, dst: WIPICIndirectPtr, x1: i32, y1: i32, x2: i32, y2: i32, pgc: WIPICWord) -> Result<()> {
    tracing::debug!("MC_grpDrawLine({:#x}, {x1}, {y1}, {x2}, {y2}, {pgc:#x})", dst.0);

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, pgc)?;
    let [x1, y1] = context_position(&gctx, x1, y1);
    let [x2, y2] = context_position(&gctx, x2, y2);
    let clip = context_clip(&gctx, &framebuffer);

    let color = framebuffer.pixel_to_color(gctx.fgpxl);
    framebuffer
        .draw(context, &gctx, move |canvas| canvas.draw_line(x1, y1, x2, y2, color, clip))
        .await
}

pub async fn draw_polygon(
    context: &mut dyn WIPICContext,
    dst: WIPICIndirectPtr,
    x_points: WIPICWord,
    y_points: WIPICWord,
    n_points: i32,
    pgc: WIPICWord,
) -> Result<()> {
    tracing::debug!("MC_grpDrawPolygon({:#x}, {x_points:#x}, {y_points:#x}, {n_points}, {pgc:#x})", dst.0);

    if n_points < 2 {
        return Ok(());
    }

    let framebuffer = FrameBuffer(read_generic(context, context.data_ptr(dst)?)?);
    let gctx: WIPICGraphicsContext = read_generic(context, pgc)?;
    let points = read_polygon_points(context, x_points, y_points, n_points, |x, y| context_position(&gctx, x, y).into())?;
    let clip = context_clip(&gctx, &framebuffer);

    let color = framebuffer.pixel_to_color(gctx.fgpxl);
    framebuffer
        .draw(context, &gctx, move |canvas| canvas.draw_polygon(&points, color, clip))
        .await
}

// Polygon vertices are parallel int arrays of x and y coordinates.
pub fn read_polygon_points(
    context: &dyn WIPICContext,
    x_points: WIPICWord,
    y_points: WIPICWord,
    n_points: i32,
    translate: impl Fn(i32, i32) -> (i32, i32),
) -> Result<Vec<(i32, i32)>> {
    (0..n_points.max(0) as u32)
        .map(|index| {
            let offset = index.wrapping_mul(size_of::<i32>() as u32);
            let x: i32 = read_generic(context, x_points.wrapping_add(offset))?;
            let y: i32 = read_generic(context, y_points.wrapping_add(offset))?;
            Ok(translate(x, y))
        })
        .collect()
}

pub async fn show_annunciator(_context: &mut dyn WIPICContext, screen: i32, set: u32) -> Result<i32> {
    tracing::warn!("stub OEMC_grpShowAnnunciator({screen}, {set})");

    Ok(0)
}

pub async fn get_annunciator_info(context: &mut dyn WIPICContext, screen: i32, command: WIPICWord, rtn_buf: WIPICWord, buf_size: i32) -> Result<i32> {
    let command = read_null_terminated_string_bytes(context, command)?;
    tracing::warn!(
        "stub OEMC_grpGetAnnunciatorInfo({screen}, {}, {rtn_buf:#x}, {buf_size})",
        String::from_utf8_lossy(&command)
    );

    // No annunciator is drawn, so its origin, size and icon count are all zero.
    write_null_terminated_string_bytes(context, rtn_buf, b"0")?;

    Ok(0)
}

pub async fn change_display_settings(_context: &mut dyn WIPICContext, disp_size_info: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::warn!("stub OEMC_grpChangeDisplaySettings({disp_size_info:#x})");

    // The emulated handset has a single display mode.
    Err(WIPICError::NotSupported.into())
}

pub async fn post_event(context: &mut dyn WIPICContext, id: i32, r#type: i32, param1: i32, param2: i32) -> Result<i32> {
    tracing::debug!("MC_grpPostEvent({id}, {type}, {param1}, {param2})");

    context.system().event_queue().push(Event::Notify { r#type, param1, param2 });

    Ok(0)
}

// it's not documented api, but lgt apps gets pointer via api call
pub async fn get_framebuffer_pointer(context: &mut dyn WIPICContext, framebuffer: WIPICIndirectPtr) -> Result<WIPICWord> {
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_POINTER({:#x})", framebuffer.0);

    let framebuffer: WIPICFramebuffer = read_generic(context, context.data_ptr(framebuffer)?)?;

    Ok(framebuffer.buf.0)
}

pub async fn get_framebuffer_width(context: &mut dyn WIPICContext, framebuffer: WIPICIndirectPtr) -> Result<i32> {
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_WIDTH({:#x})", framebuffer.0);

    let framebuffer: WIPICFramebuffer = read_generic(context, context.data_ptr(framebuffer)?)?;

    Ok(framebuffer.width as _)
}

pub async fn get_framebuffer_height(context: &mut dyn WIPICContext, framebuffer: WIPICIndirectPtr) -> Result<i32> {
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_HEIGHT({:#x})", framebuffer.0);

    let framebuffer: WIPICFramebuffer = read_generic(context, context.data_ptr(framebuffer)?)?;

    Ok(framebuffer.height as _)
}

pub async fn get_framebuffer_bpl(context: &mut dyn WIPICContext, framebuffer: WIPICIndirectPtr) -> Result<i32> {
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_BPL({:#x})", framebuffer.0);

    let framebuffer: WIPICFramebuffer = read_generic(context, context.data_ptr(framebuffer)?)?;

    Ok(framebuffer.bpl as _)
}

pub async fn get_framebuffer_bpp(context: &mut dyn WIPICContext, framebuffer: WIPICIndirectPtr) -> Result<i32> {
    tracing::debug!("MC_GRP_GET_FRAME_BUFFER_BPP({:#x})", framebuffer.0);

    let framebuffer: WIPICFramebuffer = read_generic(context, context.data_ptr(framebuffer)?)?;

    Ok(framebuffer.bpp as _)
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, vec};

    use test_utils::TestPlatform;

    use wie_backend::{DefaultTaskRunner, System};
    use wie_util::ByteWrite;

    use crate::{
        MethodImpl,
        test_context::{TestContext, guest_result},
    };

    use super::*;

    // Three RGBA pixels: transparent magenta, half-transparent magenta, opaque black.
    const PARTIAL_ALPHA_PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 3, 0, 0, 0, 1, 8, 6, 0, 0, 0, 27, 224, 20, 180, 0, 0, 0, 21, 73, 68,
        65, 84, 120, 156, 99, 248, 207, 240, 159, 225, 63, 195, 255, 6, 6, 6, 134, 255, 0, 39, 104, 5, 124, 67, 52, 97, 229, 0, 0, 0, 0, 73, 69, 78,
        68, 174, 66, 96, 130,
    ];

    #[futures_test::test]
    async fn offscreen_framebuffers_start_black() -> Result<()> {
        let mut context = TestContext::new();
        let next = context.alloc_raw(0)?;
        context.write_bytes(next, &[0xff; 0x100])?;

        let destination = create_offscreen_framebuffer(&mut context, 4, 4).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
        let image = framebuffer.image(&mut context)?;
        assert!((0..4).all(|y| (0..4).all(|x| {
            let pixel = image.get_pixel(x, y);
            (pixel.r, pixel.g, pixel.b) == (0, 0, 0)
        })));
        Ok(())
    }

    #[futures_test::test]
    async fn opaque_copy_preserves_stride_padding_and_overlapping_rows() -> Result<()> {
        let mut context = TestContext::new();
        let surface = create_offscreen_framebuffer(&mut context, 3, 3).await?;
        let record = context.data_ptr(surface)?;
        let mut framebuffer: WIPICFramebuffer = read_generic(&context, record)?;
        framebuffer.width = 2;
        write_generic(&mut context, record, framebuffer)?;
        let pixels = context.data_ptr(framebuffer.buf)?;
        let initial = [0x1111u16, 0x2222, 0x0001, 0x3333, 0x4444, 0x0002, 0x5555, 0x6666, 0x0003];
        write_generic(&mut context, pixels, initial)?;

        let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        write_generic(
            &mut context,
            graphics,
            WIPICGraphicsContext {
                mask: CONTEXT_CLIP_MASK,
                clip: [0, 1, 1, 3],
                ..Default::default()
            },
        )?;
        copy_area(&mut context, surface, 0, 1, 2, 2, 0, 0, graphics).await?;

        assert_eq!(
            read_generic::<[u16; 9], _>(&context, pixels)?,
            [0x1111, 0x2222, 0x0001, 0x1111, 0x4444, 0x0002, 0x3333, 0x6666, 0x0003]
        );
        Ok(())
    }

    #[futures_test::test]
    async fn strings_are_positioned_at_the_requested_baseline() -> Result<()> {
        let system = System::new(Box::new(TestPlatform::new()), "test-pid", "test-aid", DefaultTaskRunner);
        let mut context = TestContext::with_system(system);
        let destination = create_offscreen_framebuffer(&mut context, 32, 32).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
        framebuffer.write(&mut context, &[0; 32 * 32 * 2])?;
        let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        init_context(&mut context, graphics).await?;
        set_context(&mut context, graphics, WIPICGraphicsContextIdx::FgPixelIdx, 0xffff).await?;
        let text = context.alloc_raw(3)?;
        context.write_bytes(text, &[0xb0, 0xa1, 0])?;
        draw_string(&mut context, destination, 2, 16, text, -1, graphics).await?;

        let bottom = 16 + get_font_descent(&mut context, 0).await?;
        let image = framebuffer.image(&mut context)?;
        assert!((0..16).any(|y| (0..32).any(|x| image.get_pixel(x, y).r != 0)));
        assert!((bottom..32).all(|y| (0..32).all(|x| image.get_pixel(x, y).r == 0)));
        Ok(())
    }

    #[futures_test::test]
    async fn string_width_ending_on_a_lead_byte_measures_the_whole_character() -> Result<()> {
        let system = System::new(Box::new(TestPlatform::new()), "test-pid", "test-aid", DefaultTaskRunner);
        let mut context = TestContext::with_system(system);
        let text = context.alloc_raw(3)?;
        context.write_bytes(text, &[b'a', 0xb0, 0xa1])?;

        let whole = get_string_width(&mut context, 0, text, 3).await?;
        assert_eq!(get_string_width(&mut context, 0, text, 2).await?, whole);
        assert!(get_string_width(&mut context, 0, text, 1).await? < whole);
        Ok(())
    }

    #[futures_test::test]
    async fn null_string_pointer_is_ignored_by_text_functions() -> Result<()> {
        let system = System::new(Box::new(TestPlatform::new()), "test-pid", "test-aid", DefaultTaskRunner);
        let mut context = TestContext::with_system(system);
        context.write_bytes(0, b"abc\0")?;

        for length in [-1, 0, 3] {
            assert_eq!(read_text(&context, 0, length)?, None);
            assert_eq!(get_string_width(&mut context, 0, 0, length).await?, 0);
        }

        let destination = create_offscreen_framebuffer(&mut context, 16, 16).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
        framebuffer.write(&mut context, &[0; 16 * 16 * 2])?;
        let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        init_context(&mut context, graphics).await?;
        set_context(&mut context, graphics, WIPICGraphicsContextIdx::FgPixelIdx, 0xffff).await?;
        for length in [-1, 0, 3] {
            draw_string(&mut context, destination, 0, 16, 0, length, graphics).await?;
        }
        let image = framebuffer.image(&mut context)?;
        assert!((0..16).all(|y| (0..16).all(|x| image.get_pixel(x, y).r == 0)));
        Ok(())
    }

    #[futures_test::test]
    async fn encoded_framebuffer_region_can_be_loaded_as_an_image() -> Result<()> {
        let mut context = TestContext::new();
        let source = create_offscreen_framebuffer(&mut context, 3, 2).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(source)?)?);
        framebuffer.write(&mut context, &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0xf8, 0xe0, 0x07])?;
        let length_ptr = context.alloc_raw(4)?;
        let output = context.alloc_raw(4)?;
        for (x, y, width, height) in [(0, 0, 3, 2), (1, 1, 2, 1)] {
            let encoded = WIPICIndirectPtr(encode_image(&mut context, source, x, y, width, height, length_ptr).await?);
            assert_ne!(encoded.0, 0);
            let length: u32 = read_generic(&context, length_ptr)?;
            assert!(length > 0);
            assert_eq!(read_generic::<[u8; 2], _>(&context, context.data_ptr(encoded)?)?, *b"BM");
            guest_result(create_image(&mut context, output, encoded, 0, length).await).unwrap();
            let handle: WIPICIndirectPtr = read_generic(&context, output)?;
            let native = get_image_framebuffer(&mut context, handle).await?;
            assert_eq!(get_framebuffer_bpp(&mut context, native).await?, 16);
            assert_eq!(get_framebuffer_bpl(&mut context, native).await?, width * 2);
            let image: WIPICImage = read_generic(&context, context.data_ptr(handle)?)?;
            assert_eq!(native.0, image.img.0);
            let decoded = FrameBuffer(read_generic(&context, context.data_ptr(native)?)?).image(&mut context)?;
            assert_eq!((decoded.width(), decoded.height()), (width as u32, height as u32));
            let original = framebuffer.image(&mut context)?;
            for row in 0..height {
                for col in 0..width {
                    let expected = original.get_pixel(x + col, y + row);
                    let actual = decoded.get_pixel(col, row);
                    assert_eq!([actual.r, actual.g, actual.b], [expected.r, expected.g, expected.b]);
                }
            }
        }
        Ok(())
    }

    #[futures_test::test]
    async fn undecodable_image_data_is_a_bad_format() -> Result<()> {
        let mut context = TestContext::new();
        let buffer = context.alloc(4)?;
        let output = context.alloc_raw(4)?;
        write_generic(&mut context, output, 1u32)?;
        assert_eq!(
            guest_result(create_image(&mut context, output, buffer, 0, 0).await),
            Err(WIPICError::BadFormat)
        );
        assert_eq!(read_generic::<u32, _>(&context, output)?, 0);
        Ok(())
    }

    #[futures_test::test]
    async fn indexed_images_preserve_transparency_and_context_clipping() -> Result<()> {
        for (reserved, important, transparent) in [
            (1u16, 0x101u32, Some(1)),
            (1, 0x100, Some(0)),
            (1, 1, Some(1)),
            (0, 0x101, None),
            (1, 3, None),
        ] {
            let mut bmp = vec![0u8; 70];
            bmp[..2].copy_from_slice(b"BM");
            bmp[2..6].copy_from_slice(&70u32.to_le_bytes());
            bmp[6..8].copy_from_slice(&reserved.to_le_bytes());
            bmp[10..14].copy_from_slice(&66u32.to_le_bytes());
            bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
            bmp[18..22].copy_from_slice(&3u32.to_le_bytes());
            bmp[22..26].copy_from_slice(&1u32.to_le_bytes());
            bmp[26..28].copy_from_slice(&1u16.to_le_bytes());
            bmp[28..30].copy_from_slice(&8u16.to_le_bytes());
            bmp[34..38].copy_from_slice(&4u32.to_le_bytes());
            bmp[46..50].copy_from_slice(&3u32.to_le_bytes());
            bmp[50..54].copy_from_slice(&important.to_le_bytes());
            // Equal RGB values at distinct indices must retain independent transparency.
            bmp[54..66].copy_from_slice(&[255, 0, 255, 0, 255, 0, 255, 0, 0, 0, 0, 0]);
            bmp[66..70].copy_from_slice(&[0, 1, 2, 0]);

            let mut context = TestContext::new();
            let buffer = context.alloc(bmp.len() as u32)?;
            context.write_bytes(context.data_ptr(buffer)?, &bmp)?;
            let output = context.alloc_raw(4)?;
            guest_result(create_image(&mut context, output, buffer, 0, bmp.len() as u32).await).unwrap();
            let image: WIPICIndirectPtr = read_generic(&context, output)?;
            let native = get_image_framebuffer(&mut context, image).await?;
            assert_eq!(get_framebuffer_bpp(&mut context, native).await?, 16);
            assert_eq!(get_framebuffer_bpl(&mut context, native).await?, 6);
            let pixels = WIPICIndirectPtr(get_framebuffer_pointer(&mut context, native).await?);
            let pixels = context.data_ptr(pixels)?;
            assert_eq!(read_generic::<[u16; 3], _>(&context, pixels)?, [0xf81f, 0xf81f, 0]);
            let destination = create_offscreen_framebuffer(&mut context, 4, 1).await?;
            let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
            let graphics_context = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
            init_context(&mut context, graphics_context).await?;
            let clip = context.alloc_raw(16)?;
            write_generic(&mut context, clip, [2i32, 0, 3, 1])?;
            for clip_ptr in [clip, 0] {
                set_context(&mut context, graphics_context, WIPICGraphicsContextIdx::ClipIdx, clip_ptr).await?;
                framebuffer.write(&mut context, &[0xe0, 0x07, 0xe0, 0x07, 0xe0, 0x07, 0xe0, 0x07])?;
                draw_image(&mut context, destination, 1, 0, 3, 1, image, 0, 0, graphics_context).await?;

                let drawn = framebuffer.image(&mut context)?;
                assert_eq!(drawn.get_pixel(0, 0).g, 255);
                for index in 0..3 {
                    let color = drawn.get_pixel(index + 1, 0);
                    let expected = if transparent == Some(index) || (clip_ptr != 0 && index != 1) {
                        [0, 255, 0]
                    } else if index == 2 {
                        [0, 0, 0]
                    } else {
                        [255, 0, 255]
                    };
                    assert_eq!([color.r, color.g, color.b], expected);
                }
            }
            write_generic(&mut context, pixels + 4, 0x001fu16)?;
            draw_image(&mut context, destination, 1, 0, 3, 1, image, 0, 0, graphics_context).await?;
            let changed = framebuffer.image(&mut context)?.get_pixel(3, 0);
            assert_eq!([changed.r, changed.g, changed.b], [0, 0, 255]);
            destroy_image(&mut context, image).await?;
        }
        Ok(())
    }

    #[futures_test::test]
    async fn png_images_blend_partial_alpha_with_native_pixels() -> Result<()> {
        let mut context = TestContext::new();
        let buffer = context.alloc(PARTIAL_ALPHA_PNG.len() as u32)?;
        context.write_bytes(context.data_ptr(buffer)?, PARTIAL_ALPHA_PNG)?;
        let output = context.alloc_raw(4)?;
        guest_result(create_image(&mut context, output, buffer, 0, PARTIAL_ALPHA_PNG.len() as u32).await).unwrap();
        let image: WIPICIndirectPtr = read_generic(&context, output)?;
        let native = get_image_framebuffer(&mut context, image).await?;
        let pixels = WIPICIndirectPtr(get_framebuffer_pointer(&mut context, native).await?);
        let pixels = context.data_ptr(pixels)?;
        assert_eq!(read_generic::<[u16; 3], _>(&context, pixels)?, [0xf81f, 0xf81f, 0]);

        let destination = create_offscreen_framebuffer(&mut context, 3, 1).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
        let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        init_context(&mut context, graphics).await?;
        for (pixel, expected) in [(0xf81fu16, 0x83f0u16), (0x001f, 0x03f0)] {
            write_generic(&mut context, pixels + 2, pixel)?;
            framebuffer.write(&mut context, &[0xe0, 0x07, 0xe0, 0x07, 0xe0, 0x07])?;
            draw_image(&mut context, destination, 0, 0, 3, 1, image, 0, 0, graphics).await?;
            assert_eq!(
                read_generic::<[u16; 3], _>(&context, context.data_ptr(framebuffer.0.buf)?)?,
                [0x07e0, expected, 0]
            );
        }
        Ok(())
    }

    #[futures_test::test]
    async fn image_draws_skip_source_pixels_equal_to_the_context_transparent_pixel() -> Result<()> {
        let mut context = TestContext::new();
        let source = create_offscreen_framebuffer(&mut context, 3, 1).await?;
        FrameBuffer(read_generic(&context, context.data_ptr(source)?)?).write(&mut context, &[0x1f, 0xf8, 0, 0, 0x1f, 0])?;
        let destination = create_offscreen_framebuffer(&mut context, 3, 1).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
        let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        init_context(&mut context, graphics).await?;
        for (transparent, expected) in [
            (None, [0xf81fu16, 0, 0x001f]),
            (Some(0xf81f), [0x07e0, 0, 0x001f]),
            (Some(0), [0xf81f, 0x07e0, 0x001f]),
        ] {
            if let Some(pixel) = transparent {
                set_context(&mut context, graphics, WIPICGraphicsContextIdx::TransPixelIdx, pixel).await?;
            }
            framebuffer.write(&mut context, &[0xe0, 0x07, 0xe0, 0x07, 0xe0, 0x07])?;
            copy_frame_buffer(&mut context, destination, 0, 0, 3, 1, source, 0, 0, graphics).await?;
            assert_eq!(read_generic::<[u16; 3], _>(&context, context.data_ptr(framebuffer.0.buf)?)?, expected);
        }

        // The image mask still applies to pixels the transparent pixel (black here) keeps.
        let buffer = context.alloc(PARTIAL_ALPHA_PNG.len() as u32)?;
        context.write_bytes(context.data_ptr(buffer)?, PARTIAL_ALPHA_PNG)?;
        let output = context.alloc_raw(4)?;
        guest_result(create_image(&mut context, output, buffer, 0, PARTIAL_ALPHA_PNG.len() as u32).await).unwrap();
        let image: WIPICIndirectPtr = read_generic(&context, output)?;
        framebuffer.write(&mut context, &[0xe0, 0x07, 0xe0, 0x07, 0xe0, 0x07])?;
        draw_image(&mut context, destination, 0, 0, 3, 1, image, 0, 0, graphics).await?;
        assert_eq!(
            read_generic::<[u16; 3], _>(&context, context.data_ptr(framebuffer.0.buf)?)?,
            [0x07e0, 0x83f0, 0x07e0]
        );
        Ok(())
    }

    #[futures_test::test]
    async fn draws_pass_each_pixel_through_the_context_pixel_operation() -> Result<()> {
        async fn key(_: &mut dyn WIPICContext, src: u32, dst: u32, key: u32) -> Result<u32> {
            Ok(if src == key { dst } else { 0xf800 })
        }
        let mut context = TestContext::new();
        context.functions.push((0x1001, key.into_body().into()));
        let buffer = context.alloc(PARTIAL_ALPHA_PNG.len() as u32)?;
        context.write_bytes(context.data_ptr(buffer)?, PARTIAL_ALPHA_PNG)?;
        let output = context.alloc_raw(4)?;
        guest_result(create_image(&mut context, output, buffer, 0, PARTIAL_ALPHA_PNG.len() as u32).await).unwrap();
        let image: WIPICIndirectPtr = read_generic(&context, output)?;
        let destination = create_offscreen_framebuffer(&mut context, 3, 1).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
        framebuffer.write(&mut context, &[0xe0, 0x07, 0xe0, 0x07, 0xe0, 0x07])?;
        let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        init_context(&mut context, graphics).await?;
        set_context(&mut context, graphics, WIPICGraphicsContextIdx::FgPixelIdx, 0x5678).await?;
        set_context(&mut context, graphics, WIPICGraphicsContextIdx::PixelopIdx, 0x1001).await?;
        set_context(&mut context, graphics, WIPICGraphicsContextIdx::PixelParam1Idx, 0xf81f).await?;

        fill_rect(&mut context, destination, 0, 0, 1, 1, graphics).await?;
        // The transparent image pixel skips the operation; the half-transparent one blends its result.
        draw_image(&mut context, destination, 0, 0, 3, 1, image, 0, 0, graphics).await?;
        assert_eq!(
            context.function_calls,
            [
                (0x1001, vec![0x5678, 0x07e0, 0xf81f]),
                (0x1001, vec![0xf81f, 0x07e0, 0xf81f]),
                (0x1001, vec![0, 0x07e0, 0xf81f])
            ]
        );
        assert_eq!(
            read_generic::<[u16; 3], _>(&context, context.data_ptr(framebuffer.0.buf)?)?,
            [0xf800, 0x07e0, 0xf800]
        );
        Ok(())
    }

    #[futures_test::test]
    async fn rgb_pixels_round_trip_through_strided_guest_rows() -> Result<()> {
        let mut context = TestContext::new();
        let framebuffer = create_offscreen_framebuffer(&mut context, 2, 2).await?;
        let gc = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        init_context(&mut context, gc).await?;
        // Two rows of two pixels, 12 bytes apart.
        let source = context.alloc_raw(24)?;
        write_generic(&mut context, source, [0x00ff_0000u32, 0x0000_ff00, 0, 0x0000_00ff, 0x00ff_ffff, 0])?;
        set_rgb_pixels(&mut context, framebuffer, 0, 0, 2, 2, source, 12, gc).await?;

        let destination = context.alloc_raw(24)?;
        write_generic(&mut context, destination, [0xdead_beefu32; 6])?;
        get_rgb_pixels(&mut context, framebuffer, 0, 0, 2, 2, destination, 12).await?;
        assert_eq!(
            read_generic::<[u32; 6], _>(&context, destination)?,
            [0x00ff_0000, 0x0000_ff00, 0xdead_beef, 0x0000_00ff, 0x00ff_ffff, 0xdead_beef]
        );
        Ok(())
    }

    #[futures_test::test]
    async fn default_pixel_operations_draw_into_the_framebuffer() -> Result<()> {
        use WIPICGraphicsContextIdx::{AlphaIdx, FgPixelIdx, PixelParam1Idx, PixelopIdx, XorModeIdx};

        let mut context = TestContext::new();
        let destination = create_offscreen_framebuffer(&mut context, 1, 1).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
        let pixel = context.data_ptr(framebuffer.0.buf)?;
        let gc = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        let value = context.alloc_raw(size_of::<u32>() as u32)?;
        init_context(&mut context, gc).await?;
        set_context(&mut context, gc, FgPixelIdx, 0xf800).await?;
        put_pixel(&mut context, destination, 0, 0, gc).await?;
        assert_eq!(read_generic::<u16, _>(&context, pixel)?, 0xf800);

        set_context(&mut context, gc, PixelopIdx, 0x1001).await?;
        for (op, setting, expected) in [(AlphaIdx, 0, 0x001f), (XorModeIdx, 1, 0xf81f), (AlphaIdx, 128, 0x780f)] {
            let xor = matches!(op, XorModeIdx);
            set_context(&mut context, gc, op, setting).await?;
            get_context(&mut context, gc, XorModeIdx, value).await?;
            assert_eq!(read_generic::<u32, _>(&context, value)?, u32::from(xor));
            get_context(&mut context, gc, PixelopIdx, value).await?;
            assert_eq!(read_generic::<u32, _>(&context, value)?, 0);
            if !xor {
                get_context(&mut context, gc, PixelParam1Idx, value).await?;
                assert_eq!(read_generic::<u32, _>(&context, value)?, setting);
            }
            write_generic(&mut context, pixel, 0x001fu16)?;
            put_pixel(&mut context, destination, 0, 0, gc).await?;
            assert_eq!(read_generic::<u16, _>(&context, pixel)?, expected);
        }
        Ok(())
    }

    #[futures_test::test]
    async fn context_values_are_written_to_the_output_pointer() -> Result<()> {
        let mut context = TestContext::new();
        let ptr_context = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        let input = context.alloc_raw(16)?;
        let output = context.alloc_raw(20)?;
        init_context(&mut context, ptr_context).await?;

        let set = set_context.into_body();
        let get = get_context.into_body();
        for (op, value) in [
            (1, 0x12345678),
            (2, 0x87654321),
            (3, 0xff00ff),
            (4, 128),
            (5, 0x1001),
            (6, 42),
            (7, 8),
            (8, 1),
        ] {
            set.call(&mut context, &[ptr_context, op, value]).await?;
            write_generic(&mut context, output, [0xccccccccu32; 5])?;
            get.call(&mut context, &[ptr_context, op, output]).await?;
            assert_eq!(
                read_generic::<[u32; 5], _>(&context, output)?,
                [value, 0xcccccccc, 0xcccccccc, 0xcccccccc, 0xcccccccc]
            );
        }

        write_generic(&mut context, input, [-70000i32, -8, 176, 220])?;
        set.call(&mut context, &[ptr_context, 0, input]).await?;
        write_generic(&mut context, output, [999i32; 5])?;
        get.call(&mut context, &[ptr_context, 0, output]).await?;
        assert_eq!(read_generic::<[i32; 5], _>(&context, output)?, [-70000, -8, 176, 220, 999]);

        let graphics: WIPICGraphicsContext = read_generic(&context, ptr_context)?;
        assert_eq!(graphics.mask & 1, 1);
        set.call(&mut context, &[ptr_context, 0, 0]).await?;
        let graphics: WIPICGraphicsContext = read_generic(&context, ptr_context)?;
        assert_eq!(graphics.mask & 1, 0);
        assert_eq!(graphics.fgpxl, 0x12345678);

        write_generic(&mut context, input, [-12i32, 70000])?;
        set.call(&mut context, &[ptr_context, 10, input]).await?;
        write_generic(&mut context, output, [999i32; 5])?;
        get.call(&mut context, &[ptr_context, 10, output]).await?;
        assert_eq!(read_generic::<[i32; 5], _>(&context, output)?, [-12, 70000, 999, 999, 999]);

        set.call(&mut context, &[ptr_context, 10, 0]).await?;
        let graphics: WIPICGraphicsContext = read_generic(&context, ptr_context)?;
        assert_eq!(graphics.offset, [0, 0]);
        assert_eq!(graphics.mask & CONTEXT_OFFSET_MASK, 0);

        get.call(&mut context, &[ptr_context, 0xff, output]).await?;
        assert_eq!(read_generic::<[i32; 5], _>(&context, output)?, [-12, 70000, 999, 999, 999]);
        Ok(())
    }

    #[futures_test::test]
    async fn draws_apply_the_context_origin_and_clip() -> Result<()> {
        let mut context = TestContext::new();
        let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        init_context(&mut context, graphics).await?;
        set_context(&mut context, graphics, WIPICGraphicsContextIdx::FgPixelIdx, 0x5678).await?;
        let clip = context.alloc_raw(16)?;
        write_generic(&mut context, clip, [1i32, 0, 3, 1])?;
        set_context(&mut context, graphics, WIPICGraphicsContextIdx::ClipIdx, clip).await?;
        let offset = context.alloc_raw(8)?;
        write_generic(&mut context, offset, [2i32, 0])?;
        set_context(&mut context, graphics, WIPICGraphicsContextIdx::OffsetIdx, offset).await?;

        let destination = create_offscreen_framebuffer(&mut context, 4, 1).await?;
        fill_rect(&mut context, destination, 0, 0, 3, 1, graphics).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
        assert_eq!(
            read_generic::<[u16; 4], _>(&context, context.data_ptr(framebuffer.0.buf)?)?,
            [0, 0, 0x5678, 0]
        );
        Ok(())
    }

    #[futures_test::test]
    async fn filled_polygons_cover_only_their_interior() -> Result<()> {
        let mut context = TestContext::new();
        let graphics = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32)?;
        init_context(&mut context, graphics).await?;
        set_context(&mut context, graphics, WIPICGraphicsContextIdx::FgPixelIdx, 0x5678).await?;
        let x_points = context.alloc_raw(12)?;
        write_generic(&mut context, x_points, [0i32, 4, 0])?;
        let y_points = context.alloc_raw(12)?;
        write_generic(&mut context, y_points, [0i32, 0, 4])?;

        let destination = create_offscreen_framebuffer(&mut context, 4, 4).await?;
        fill_polygon(&mut context, destination, x_points, y_points, 3, graphics).await?;
        let framebuffer = FrameBuffer(read_generic(&context, context.data_ptr(destination)?)?);
        let pixels: [[u16; 4]; 4] = read_generic(&context, context.data_ptr(framebuffer.0.buf)?)?;
        assert_eq!(pixels[1][1], 0x5678);
        assert_eq!(pixels[3][3], 0);
        Ok(())
    }
}
