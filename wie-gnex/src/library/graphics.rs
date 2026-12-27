pub mod image;
pub mod text;

use alloc::{format, vec::Vec};

use wie_backend::{
    System,
    canvas::{Canvas, Clip, Color, ImageBufferCanvas, PixelType, Rasterizer, Rgb8Pixel, Rgb565Pixel, VecImageBuffer},
};
use wie_util::{Result, WieError};

use self::text::TextStyle;
use super::{Context, memory::cells};
use crate::{
    media::{master_color, nearest_index, palette_color, rgb_entry},
    vm::Vm,
};

type Surface = ImageBufferCanvas<VecImageBuffer<Rgb8Pixel>>;

pub struct Graphics {
    buffers: [Surface; 2],
    active: usize,
    presented: Surface,
    bounds: Clip,
    clip: Clip,
    color: Color,
    gamma: i32,
    alpha: i32,
    zoom: i32,
    mirror: i32,
    rotation: i32,
    font: TextStyle,
}

impl Graphics {
    pub fn new(width: u32, height: u32) -> Self {
        let surface = || ImageBufferCanvas::new(VecImageBuffer::new(width, height));
        let bounds = Clip { x: 0, y: 0, width, height };
        Self {
            buffers: [surface(), surface()],
            active: 0,
            presented: surface(),
            bounds,
            clip: bounds,
            color: Rgb8Pixel::to_color(0),
            gamma: 3,
            alpha: 0,
            zoom: 0,
            mirror: 0,
            rotation: 0,
            font: TextStyle::default(),
        }
    }

    pub fn redraw(&self, system: &System) {
        system.platform().screen().paint(self.presented.image());
    }

    /// The buffer drawing APIs write to, selected by SetActiveBuffer.
    fn canvas(&mut self) -> &mut Surface {
        &mut self.buffers[self.active]
    }
}

pub async fn get_lcd_info(context: &mut Context<'_>, info: i32) -> Result<()> {
    tracing::debug!("GetLcdInfo({info})");

    let info = cells(context.vm, info, 4)?;
    let bounds = context.library.graphics.bounds;
    let (width, height) = (bounds.width as i32, bounds.height as i32);
    // MGL_LCD_16BIT_COLOR, the device format used by GetPixel and PutPixelDev.
    context.vm.cells[info].copy_from_slice(&[width * height * 2, width, height, 6]);
    Ok(())
}

pub async fn get_white(_context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetWhite()");

    Ok(0)
}

pub async fn get_black(_context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetBlack()");

    Ok(3)
}

pub async fn get_transparent(_context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetTransparent()");

    Ok(4)
}

pub async fn get_color(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetColor()");

    let color = context.library.graphics.color;
    Ok(if color.a == 0 { 4 } else { nearest_index(color) })
}

pub async fn set_color(context: &mut Context<'_>, color: i32) -> Result<()> {
    tracing::debug!("SetColor({color})");

    context.library.graphics.color = master_color(color)?;
    Ok(())
}

pub async fn set_color_rgb(context: &mut Context<'_>, r: i32, g: i32, b: i32) -> Result<()> {
    tracing::debug!("SetColorRGB({r}, {g}, {b})");

    context.library.graphics.color = rgb(r, g, b);
    Ok(())
}

pub async fn set_color_rgb_array(context: &mut Context<'_>, rgb: i32) -> Result<()> {
    tracing::debug!("SetColorRGB({rgb})");

    context.library.graphics.color = rgb_array(context.vm, rgb)?;
    Ok(())
}

pub async fn get_gamma(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetGamma()");

    Ok(context.library.graphics.gamma)
}

pub async fn set_gamma(context: &mut Context<'_>, gamma: i32) -> Result<()> {
    tracing::debug!("SetGamma({gamma})");

    context.library.graphics.gamma = gamma.clamp(0, 6);
    Ok(())
}

pub async fn get_image_alpha(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetImageAlpha()");

    Ok(context.library.graphics.alpha)
}

pub async fn set_image_alpha(context: &mut Context<'_>, alpha: i32) -> Result<()> {
    tracing::debug!("SetImageAlpha({alpha})");

    context.library.graphics.alpha = alpha;
    Ok(())
}

pub async fn get_image_zoom(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetImageZoom()");

    Ok(context.library.graphics.zoom)
}

pub async fn set_image_zoom(context: &mut Context<'_>, zoom: i32) -> Result<()> {
    tracing::debug!("SetImageZoom({zoom})");

    context.library.graphics.zoom = zoom;
    Ok(())
}

pub async fn get_image_mirror(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetImageMirror()");

    Ok(context.library.graphics.mirror)
}

pub async fn set_image_mirror(context: &mut Context<'_>, mirror: i32) -> Result<()> {
    tracing::debug!("SetImageMirror({mirror})");

    context.library.graphics.mirror = mirror;
    Ok(())
}

pub async fn get_image_rotate(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetImageRotate()");

    Ok(context.library.graphics.rotation)
}

pub async fn set_image_rotate(context: &mut Context<'_>, rotation: i32) -> Result<()> {
    tracing::debug!("SetImageRotate({rotation})");

    context.library.graphics.rotation = rotation;
    Ok(())
}

pub async fn get_active_buffer(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetActiveBuffer()");

    Ok(context.library.graphics.active as i32)
}

pub async fn set_active_buffer(context: &mut Context<'_>, buffer: i32) -> Result<()> {
    tracing::debug!("SetActiveBuffer({buffer})");

    context.library.graphics.active = usize::from(buffer == 1);
    Ok(())
}

pub async fn set_clip(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32) -> Result<()> {
    tracing::debug!("SetClip({x1}, {y1}, {x2}, {y2})");

    let graphics = &mut context.library.graphics;
    graphics.clip = rectangle(x1, y1, x2, y2).intersect(&graphics.bounds);
    Ok(())
}

pub async fn reset_clip(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("ResetClip()");

    let graphics = &mut context.library.graphics;
    graphics.clip = graphics.bounds;
    Ok(())
}

pub async fn get_clip(context: &mut Context<'_>, position: i32) -> Result<()> {
    tracing::debug!("GetClip({position})");

    let c = context.library.graphics.clip;
    let area = cells(context.vm, position, 4)?;
    context.vm.cells[area].copy_from_slice(&[c.x, c.y, c.x + c.width as i32 - 1, c.y + c.height as i32 - 1]);
    Ok(())
}

pub async fn clear(context: &mut Context<'_>, color: i32) -> Result<()> {
    tracing::debug!("Clear({color})");

    fill_screen(&mut context.library.graphics, master_color(color)?);
    Ok(())
}

pub async fn clear_white(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("ClearWhite()");

    fill_screen(&mut context.library.graphics, Rgb8Pixel::to_color(0xffffff));
    Ok(())
}

pub async fn clear_black(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("ClearBlack()");

    fill_screen(&mut context.library.graphics, Rgb8Pixel::to_color(0));
    Ok(())
}

pub async fn clear_rgb(context: &mut Context<'_>, r: i32, g: i32, b: i32) -> Result<()> {
    tracing::debug!("ClearRGB({r}, {g}, {b})");

    fill_screen(&mut context.library.graphics, rgb(r, g, b));
    Ok(())
}

pub async fn clear_rgb_array(context: &mut Context<'_>, rgb: i32) -> Result<()> {
    tracing::debug!("ClearRGB({rgb})");

    let color = rgb_array(context.vm, rgb)?;
    fill_screen(&mut context.library.graphics, color);
    Ok(())
}

/// Fills the whole active buffer, ignoring the clip.
fn fill_screen(graphics: &mut Graphics, color: Color) {
    let bounds = graphics.bounds;
    graphics.canvas().fill_rect(0, 0, bounds.width, bounds.height, color, bounds);
}

pub async fn clear_partial(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32, color: i32) -> Result<()> {
    tracing::debug!("ClearPartial({x1}, {y1}, {x2}, {y2}, {color})");

    fill_area(&mut context.library.graphics, rectangle(x1, y1, x2, y2), master_color(color)?);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn clear_partial_rgb(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32, r: i32, g: i32, b: i32) -> Result<()> {
    tracing::debug!("ClearPartialRGB({x1}, {y1}, {x2}, {y2}, {r}, {g}, {b})");

    fill_area(&mut context.library.graphics, rectangle(x1, y1, x2, y2), rgb(r, g, b));
    Ok(())
}

/// Fills `area` of the active buffer, ignoring the clip.
fn fill_area(graphics: &mut Graphics, area: Clip, color: Color) {
    let bounds = graphics.bounds;
    graphics.canvas().fill_rect(area.x, area.y, area.width, area.height, color, bounds);
}

pub async fn put_pixel(context: &mut Context<'_>, x: i32, y: i32, color: i32) -> Result<()> {
    tracing::debug!("PutPixel({x}, {y}, {color})");

    draw_pixel(&mut context.library.graphics, x, y, master_color(color)?);
    Ok(())
}

pub async fn put_pixel_rgb(context: &mut Context<'_>, x: i32, y: i32, r: i32, g: i32, b: i32) -> Result<()> {
    tracing::debug!("PutPixelRGB({x}, {y}, {r}, {g}, {b})");

    draw_pixel(&mut context.library.graphics, x, y, rgb(r, g, b));
    Ok(())
}

pub async fn put_pixel_rgb_array(context: &mut Context<'_>, x: i32, y: i32, rgb: i32) -> Result<()> {
    tracing::debug!("PutPixelRGB({x}, {y}, {rgb})");

    let color = rgb_array(context.vm, rgb)?;
    draw_pixel(&mut context.library.graphics, x, y, color);
    Ok(())
}

pub async fn put_pixel_dev(context: &mut Context<'_>, x: i32, y: i32, color: i32) -> Result<()> {
    tracing::debug!("PutPixelDev({x}, {y}, {color})");

    draw_pixel(&mut context.library.graphics, x, y, Rgb565Pixel::to_color(color as u16));
    Ok(())
}

fn draw_pixel(graphics: &mut Graphics, x: i32, y: i32, color: Color) {
    let clip = graphics.clip;
    graphics.canvas().put_pixel(x, y, color, clip);
}

pub async fn get_pixel(context: &mut Context<'_>, x: i32, y: i32) -> Result<i32> {
    tracing::debug!("GetPixel({x}, {y})");

    let pixel = context.library.graphics.canvas().get_pixel(x, y);
    Ok(pixel.map_or(0, |c| i32::from(Rgb565Pixel::from_color(c))))
}

pub async fn get_pixel_rgb(context: &mut Context<'_>, x: i32, y: i32, rgb: i32) -> Result<()> {
    tracing::debug!("GetPixelRGB({x}, {y}, {rgb})");

    let out = cells(context.vm, rgb, 3)?;
    if let Some(c) = context.library.graphics.canvas().get_pixel(x, y) {
        context.vm.cells[out].copy_from_slice(&[c.r.into(), c.g.into(), c.b.into()]);
    }
    Ok(())
}

pub async fn rgb_to_dev(_context: &mut Context<'_>, r: i32, g: i32, b: i32) -> Result<i32> {
    tracing::debug!("RGBToDev({r}, {g}, {b})");

    Ok(i32::from(Rgb565Pixel::from_color(rgb(r, g, b))))
}

pub async fn rgb_to_index(_context: &mut Context<'_>, r: i32, g: i32, b: i32) -> Result<i32> {
    tracing::debug!("RGBToIndex({r}, {g}, {b})");

    Ok(nearest_index(rgb(r, g, b)))
}

pub async fn cvt_color_rgb(context: &mut Context<'_>, rgb: i32) -> Result<i32> {
    tracing::debug!("CvtColorRGB({rgb})");

    Ok(nearest_index(rgb_array(context.vm, rgb)?))
}

pub async fn draw_line(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32) -> Result<()> {
    tracing::debug!("DrawLine({x1}, {y1}, {x2}, {y2})");

    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().draw_line(x1, y1, x2, y2, color, clip);
    Ok(())
}

pub async fn draw_h_line(context: &mut Context<'_>, x1: i32, x2: i32, y: i32) -> Result<()> {
    tracing::debug!("DrawHLine({x1}, {x2}, {y})");

    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().draw_line(x1, y, x2, y, color, clip);
    Ok(())
}

pub async fn draw_v_line(context: &mut Context<'_>, x: i32, y1: i32, y2: i32) -> Result<()> {
    tracing::debug!("DrawVLine({x}, {y1}, {y2})");

    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().draw_line(x, y1, x, y2, color, clip);
    Ok(())
}

pub async fn draw_rect(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32) -> Result<()> {
    tracing::debug!("DrawRect({x1}, {y1}, {x2}, {y2})");

    let Clip { x, y, width, height } = rectangle(x1, y1, x2, y2);
    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().draw_rect(x, y, width, height, color, clip);
    Ok(())
}

pub async fn fill_rect(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32) -> Result<()> {
    tracing::debug!("FillRect({x1}, {y1}, {x2}, {y2})");

    let Clip { x, y, width, height } = rectangle(x1, y1, x2, y2);
    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().fill_rect(x, y, width, height, color, clip);
    Ok(())
}

pub async fn fill_rect_ex(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32, alpha: i32) -> Result<()> {
    tracing::debug!("FillRectEx({x1}, {y1}, {x2}, {y2}, {alpha})");

    let graphics = &mut context.library.graphics;
    let area = rectangle(x1, y1, x2, y2).intersect(&graphics.clip);
    let color = graphics.color;
    let canvas = graphics.canvas();
    for py in area.y..area.y + area.height as i32 {
        for px in area.x..area.x + area.width as i32 {
            composite(canvas, px, py, color, Alpha::Factor(alpha));
        }
    }
    Ok(())
}

pub async fn draw_rect_round(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32, radius: i32) -> Result<()> {
    tracing::debug!("DrawRectRound({x1}, {y1}, {x2}, {y2}, {radius})");

    let Clip { x, y, width, height } = rectangle(x1, y1, x2, y2);
    let diameter = radius.max(0) as u32 * 2;
    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().draw_round_rect(x, y, width, height, diameter, diameter, color, clip);
    Ok(())
}

pub async fn fill_rect_round(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32, radius: i32) -> Result<()> {
    tracing::debug!("FillRectRound({x1}, {y1}, {x2}, {y2}, {radius})");

    let Clip { x, y, width, height } = rectangle(x1, y1, x2, y2);
    let diameter = radius.max(0) as u32 * 2;
    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().fill_round_rect(x, y, width, height, diameter, diameter, color, clip);
    Ok(())
}

pub async fn invert_rect(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32) -> Result<()> {
    tracing::debug!("InvertRect({x1}, {y1}, {x2}, {y2})");

    let Clip { x, y, width, height } = rectangle(x1, y1, x2, y2);
    let graphics = &mut context.library.graphics;
    let clip = graphics.clip;
    graphics.canvas().invert_rect(x, y, width, height, clip);
    Ok(())
}

pub async fn draw_ellipse(context: &mut Context<'_>, x: i32, y: i32, rx: i32, ry: i32) -> Result<()> {
    tracing::debug!("DrawEllipse({x}, {y}, {rx}, {ry})");

    let Clip { x, y, width, height } = ellipse_bounds(x, y, rx, ry);
    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().draw_arc(x, y, width, height, 0, 360, color, clip);
    Ok(())
}

pub async fn fill_ellipse(context: &mut Context<'_>, x: i32, y: i32, rx: i32, ry: i32) -> Result<()> {
    tracing::debug!("FillEllipse({x}, {y}, {rx}, {ry})");

    let Clip { x, y, width, height } = ellipse_bounds(x, y, rx, ry);
    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().fill_arc(x, y, width, height, 0, 360, color, clip);
    Ok(())
}

/// The bounding box of an ellipse centred on (`x`, `y`) with radii `rx` and `ry`.
fn ellipse_bounds(x: i32, y: i32, rx: i32, ry: i32) -> Clip {
    Clip {
        x: x.saturating_sub(rx),
        y: y.saturating_sub(ry),
        width: rx.max(0) as u32 * 2 + 1,
        height: ry.max(0) as u32 * 2 + 1,
    }
}

pub async fn draw_poly(context: &mut Context<'_>, xs: i32, ys: i32, count: i32) -> Result<()> {
    tracing::debug!("DrawPoly({xs}, {ys}, {count})");

    let Some(points) = polygon(context.vm, xs, ys, count)? else {
        return Ok(());
    };
    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    graphics.canvas().draw_polygon(&points, color, clip);
    Ok(())
}

pub async fn fill_poly(context: &mut Context<'_>, xs: i32, ys: i32, count: i32) -> Result<()> {
    tracing::debug!("FillPoly({xs}, {ys}, {count})");

    let Some(points) = polygon(context.vm, xs, ys, count)? else {
        return Ok(());
    };
    let graphics = &mut context.library.graphics;
    let (color, clip) = (graphics.color, graphics.clip);
    let canvas = graphics.canvas();
    let mut intersections = Vec::with_capacity(points.len());
    for y in clip.y..clip.y + clip.height as i32 {
        intersections.clear();
        for (&(x0, y0), &(x1, y1)) in points.iter().zip(points.iter().cycle().skip(1)) {
            if (y0 <= y && y < y1) || (y1 <= y && y < y0) {
                let t = (f64::from(y) - f64::from(y0)) / (f64::from(y1) - f64::from(y0));
                intersections.push(f64::from(x0) + t * (f64::from(x1) - f64::from(x0)));
            }
        }
        intersections.sort_unstable_by(f64::total_cmp);
        for span in intersections.as_chunks::<2>().0 {
            canvas.draw_line(span[0].ceil() as i32, y, span[1].floor() as i32, y, color, clip);
        }
    }
    canvas.draw_polygon(&points, color, clip);
    Ok(())
}

/// Reads `count` vertices from the coordinate arrays, or `None` for fewer than three.
fn polygon(vm: &Vm, xs: i32, ys: i32, count: i32) -> Result<Option<Vec<(i32, i32)>>> {
    let count = count.max(0) as usize;
    if count < 3 {
        return Ok(None);
    }
    let xs = &vm.cells[cells(vm, xs, count)?];
    let ys = &vm.cells[cells(vm, ys, count)?];
    Ok(Some(xs.iter().copied().zip(ys.iter().copied()).collect()))
}

pub async fn set_palette(context: &mut Context<'_>, palette: i32, source: i32) -> Result<()> {
    tracing::debug!("SetPalette({palette}, {source})");

    let vm = &mut *context.vm;
    let kind = vm.cells[cells(vm, source, 1)?.start];
    let count = match kind {
        2 => 1,
        3 | 5 => 2,
        6 => 4,
        4 | 7 => 16,
        8 => 256,
        _ => return Err(WieError::Unimplemented(format!("palette type {kind}"))),
    };
    let source = cells(vm, source, count + 1)?;
    let destination = cells(vm, palette, source.len())?;
    vm.cells.copy_within(source, destination.start);
    Ok(())
}

pub async fn get_palette_color(context: &mut Context<'_>, image: i32, index: i32) -> Result<i32> {
    tracing::debug!("GetPaletteColor({image}, {index})");

    let Some(entry) = context.vm.media.entries.get(image as usize) else {
        return Ok(-1);
    };
    let extent = entry.extent.clone();
    Ok(palette_color(&mut context.vm.media.bytes[extent], index, None))
}

pub async fn set_palette_color(context: &mut Context<'_>, image: i32, index: i32, color: i32) -> Result<i32> {
    tracing::debug!("SetPaletteColor({image}, {index}, {color})");

    let Some(entry) = context.vm.media.entries.get(image as usize) else {
        return Ok(-1);
    };
    let extent = entry.extent.clone();
    Ok(palette_color(&mut context.vm.media.bytes[extent], index, Some(color)))
}

pub async fn get_palette_color_rgb(context: &mut Context<'_>, image: i32, index: i32, rgb: i32) -> Result<i32> {
    tracing::debug!("GetPaletteColorRGB({image}, {index}, {rgb})");

    let vm = &mut *context.vm;
    let output = cells(vm, rgb, 3)?;
    let Some(entry) = vm.media.entries.get(image as usize) else {
        return Ok(-1);
    };
    let bytes = &vm.media.bytes[entry.extent.clone()];
    let output = &mut vm.cells[output];
    let Some(o) = rgb_entry(bytes, index) else {
        output.fill(0);
        return Ok(-1);
    };
    for (dst, &byte) in output.iter_mut().zip(&bytes[o..o + 3]) {
        *dst = i32::from(byte);
    }
    Ok(0)
}

pub async fn set_palette_color_rgb(context: &mut Context<'_>, image: i32, index: i32, r: i32, g: i32, b: i32) -> Result<i32> {
    tracing::debug!("SetPaletteColorRGB({image}, {index}, {r}, {g}, {b})");

    let Some(entry) = context.vm.media.entries.get(image as usize) else {
        return Ok(-1);
    };
    let bytes = &mut context.vm.media.bytes[entry.extent.clone()];
    let Some(o) = rgb_entry(bytes, index) else {
        return Ok(-1);
    };
    bytes[o..o + 3].copy_from_slice(&[r as u8, g as u8, b as u8]);
    Ok(0)
}

pub async fn save_lcd(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("SaveLCD()");

    save_front_buffer(&mut context.library.graphics);
    Ok(())
}

pub async fn restore_lcd(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("RestoreLCD()");

    restore_front_buffer(&mut context.library.graphics);
    Ok(())
}

pub async fn copy_lcd(context: &mut Context<'_>, direction: i32) -> Result<()> {
    tracing::debug!("CopyLCD({direction})");

    if direction == 0 {
        save_front_buffer(&mut context.library.graphics);
    } else {
        restore_front_buffer(&mut context.library.graphics);
    }
    Ok(())
}

/// Copies the front buffer to the back buffer.
fn save_front_buffer(graphics: &mut Graphics) {
    let bounds = graphics.bounds;
    let [front, back] = &mut graphics.buffers;
    back.draw(0, 0, bounds.width, bounds.height, front.image(), 0, 0, bounds);
}

/// Copies the back buffer to the front buffer.
fn restore_front_buffer(graphics: &mut Graphics) {
    let bounds = graphics.bounds;
    let [front, back] = &mut graphics.buffers;
    front.draw(0, 0, bounds.width, bounds.height, back.image(), 0, 0, bounds);
}

pub async fn scroll_lcd(context: &mut Context<'_>, buffer: i32, dx: i32, dy: i32, wrap: i32) -> Result<()> {
    tracing::debug!("ScrollLCD({buffer}, {dx}, {dy}, {wrap})");

    let graphics = &mut context.library.graphics;
    let w = graphics.bounds.width as i64;
    let h = graphics.bounds.height as i64;
    let canvas = &mut graphics.buffers[usize::from(buffer == 1)];
    let pixels = canvas.image().colors();
    for y in 0..h {
        for x in 0..w {
            let (mut sx, mut sy) = (x - i64::from(dx), y - i64::from(dy));
            if wrap != 0 {
                (sx, sy) = (sx.rem_euclid(w), sy.rem_euclid(h));
            }
            let color = if (0..w).contains(&sx) && (0..h).contains(&sy) {
                pixels[(sy * w + sx) as usize]
            } else {
                Rgb8Pixel::to_color(0xffffff)
            };
            canvas.write_sample(x as i32, y as i32, color, false);
        }
    }
    Ok(())
}

pub async fn flush(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("Flush()");

    let graphics = &mut context.library.graphics;
    let bounds = graphics.bounds;
    present(graphics, bounds, context.system);
    Ok(())
}

pub async fn flush_partial(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32) -> Result<()> {
    tracing::debug!("FlushPartial({x1}, {y1}, {x2}, {y2})");

    let graphics = &mut context.library.graphics;
    let area = rectangle(x1, y1, x2, y2).intersect(&graphics.bounds);
    present(graphics, area, context.system);
    Ok(())
}

/// Shows `area` of the front buffer on the screen.
fn present(graphics: &mut Graphics, area: Clip, system: &System) {
    graphics.presented.draw(
        area.x,
        area.y,
        area.width,
        area.height,
        graphics.buffers[0].image(),
        area.x,
        area.y,
        graphics.bounds,
    );
    graphics.redraw(system);
}

fn rectangle(x1: i32, y1: i32, x2: i32, y2: i32) -> Clip {
    Clip {
        x: x1,
        y: y1,
        width: (i64::from(x2) - i64::from(x1) + 1).clamp(0, i64::from(u32::MAX)) as u32,
        height: (i64::from(y2) - i64::from(y1) + 1).clamp(0, i64::from(u32::MAX)) as u32,
    }
}

/// An opaque colour from GNEX's separate red, green and blue arguments.
fn rgb(r: i32, g: i32, b: i32) -> Color {
    Color {
        a: 255,
        r: r as u8,
        g: g as u8,
        b: b as u8,
    }
}

/// An opaque colour from the three-element RGB array that GVM passes instead.
fn rgb_array(vm: &Vm, address: i32) -> Result<Color> {
    let components = &vm.cells[cells(vm, address, 3)?];
    Ok(rgb(components[0], components[1], components[2]))
}

#[derive(Clone, Copy)]
enum Alpha {
    Factor(i32),
    Opacity(u8),
}

fn composite(canvas: &mut Surface, x: i32, y: i32, mut color: Color, alpha: Alpha) {
    if color.a == 0 {
        return;
    }
    match alpha {
        Alpha::Factor(mode @ (4 | 5)) => {
            let Some(background) = canvas.get_pixel(x, y) else {
                return;
            };
            if mode == 4 {
                color = Color {
                    a: 255,
                    r: !background.r,
                    g: !background.g,
                    b: !background.b,
                };
            } else {
                color = Color {
                    a: 255,
                    r: color.r ^ background.r,
                    g: color.g ^ background.g,
                    b: color.b ^ background.b,
                };
            }
        }
        Alpha::Opacity(value) => color.a = value,
        Alpha::Factor(1) => color.a = 191,
        Alpha::Factor(2) => color.a = 128,
        Alpha::Factor(3) => color.a = 64,
        _ => {}
    }
    canvas.write_sample(x, y, color, color.a < 255);
}
