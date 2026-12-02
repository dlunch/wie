#![allow(clippy::too_many_arguments)]

use alloc::{string::String, vec, vec::Vec};

use wie_backend::canvas::{Clip, Color, Image, PixelType, Rgb8Pixel};
use wie_util::{Result, read_null_terminated_string_bytes};

use crate::{WIPICContext, api::graphics::FrameBuffer};

pub fn read_text(context: &dyn WIPICContext, address: u32, length: i32) -> Result<Option<String>> {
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

fn write_canvas<F>(context: &mut dyn WIPICContext, framebuffer: &FrameBuffer, operation: F) -> Result<()>
where
    F: FnOnce(&mut dyn wie_backend::canvas::Canvas),
{
    let mut canvas = framebuffer.canvas(context)?;
    operation(&mut *canvas);
    canvas.flush()
}

pub fn put_pixel(context: &mut dyn WIPICContext, framebuffer: &FrameBuffer, x: i32, y: i32, color: Color, clip: Clip) -> Result<()> {
    write_canvas(context, framebuffer, |canvas| canvas.put_pixel(x, y, color, clip))
}

pub fn fill_rect(
    context: &mut dyn WIPICContext,
    framebuffer: &FrameBuffer,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    color: Color,
    clip: Clip,
) -> Result<()> {
    write_canvas(context, framebuffer, |canvas| canvas.fill_rect(x, y, width, height, color, clip))
}

pub fn draw_line(
    context: &mut dyn WIPICContext,
    framebuffer: &FrameBuffer,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: Color,
    clip: Clip,
) -> Result<()> {
    write_canvas(context, framebuffer, |canvas| canvas.draw_line(x1, y1, x2, y2, color, clip))
}

pub fn draw_rect(
    context: &mut dyn WIPICContext,
    framebuffer: &FrameBuffer,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    color: Color,
    clip: Clip,
) -> Result<()> {
    write_canvas(context, framebuffer, |canvas| canvas.draw_rect(x, y, width, height, color, clip))
}

pub fn draw_arc(
    context: &mut dyn WIPICContext,
    framebuffer: &FrameBuffer,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    start_angle: i32,
    arc_angle: i32,
    color: Color,
    clip: Clip,
) -> Result<()> {
    write_canvas(context, framebuffer, |canvas| {
        canvas.draw_arc(x, y, width, height, start_angle, arc_angle, color, clip)
    })
}

pub fn fill_arc(
    context: &mut dyn WIPICContext,
    framebuffer: &FrameBuffer,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    start_angle: i32,
    arc_angle: i32,
    color: Color,
    clip: Clip,
) -> Result<()> {
    write_canvas(context, framebuffer, |canvas| {
        canvas.fill_arc(x, y, width, height, start_angle, arc_angle, color, clip)
    })
}

pub fn draw_image(
    context: &mut dyn WIPICContext,
    framebuffer: &FrameBuffer,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    image: &dyn Image,
    source_x: i32,
    source_y: i32,
    clip: Clip,
) -> Result<()> {
    write_canvas(context, framebuffer, |canvas| {
        canvas.draw(x, y, width, height, image, source_x, source_y, clip)
    })
}

/// Draws `string` with its text cell's top-left corner at (`x`, `y`).
pub fn draw_text(context: &mut dyn WIPICContext, framebuffer: &FrameBuffer, string: &str, x: i32, y: i32, color: Color, clip: Clip) -> Result<()> {
    let font = context.system().platform().font().clone();
    write_canvas(context, framebuffer, |canvas| {
        canvas.draw_text(&font, string, x, y, wie_backend::canvas::TextAlignment::Left, color, clip)
    })
}

fn rgb_row_bytes(width: i32, stride: i32) -> Option<usize> {
    if width <= 0 || stride <= 0 {
        return None;
    }

    let row_bytes = (width as usize).checked_mul(4)?;
    (stride as usize >= row_bytes).then_some(row_bytes)
}

pub fn get_rgb_pixels(
    context: &mut dyn WIPICContext,
    image: &dyn Image,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    destination: u32,
    destination_bpl: i32,
) -> Result<()> {
    if height <= 0 {
        return Ok(());
    }
    let Some(row_bytes) = rgb_row_bytes(width, destination_bpl) else {
        return Ok(());
    };

    let mut row = vec![0; row_bytes];
    for row_index in 0..height {
        for column in 0..width {
            let source_x = x.wrapping_add(column);
            let source_y = y.wrapping_add(row_index);
            let color = if source_x < 0 || source_y < 0 || source_x >= image.width() as i32 || source_y >= image.height() as i32 {
                Color { a: 0, r: 0, g: 0, b: 0 }
            } else {
                image.get_pixel(source_x, source_y)
            };
            let offset = column as usize * 4;
            row[offset..offset + 4].copy_from_slice(&Rgb8Pixel::from_color(color).to_le_bytes());
        }
        let address = destination
            .checked_add(
                (row_index as u32)
                    .checked_mul(destination_bpl as u32)
                    .ok_or(wie_util::WieError::AllocationFailure)?,
            )
            .ok_or(wie_util::WieError::AllocationFailure)?;
        context.write_bytes(address, &row)?;
    }
    Ok(())
}

pub fn set_rgb_pixels(
    context: &mut dyn WIPICContext,
    framebuffer: &FrameBuffer,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    source: u32,
    source_bpl: i32,
    clip: Clip,
) -> Result<()> {
    let Some(rows) = RgbRows::read(context, width, height, source, source_bpl)? else {
        return Ok(());
    };
    write_canvas(context, framebuffer, |canvas| rows.draw(x, y, |x, y, c| canvas.put_pixel(x, y, c, clip)))
}

pub struct RgbRows {
    pixels: Vec<u8>,
    row_bytes: usize,
}

impl RgbRows {
    pub fn read(context: &dyn WIPICContext, width: i32, height: i32, source: u32, source_bpl: i32) -> Result<Option<Self>> {
        if height <= 0 {
            return Ok(None);
        }
        let Some(row_bytes) = rgb_row_bytes(width, source_bpl) else {
            return Ok(None);
        };
        let Some(total_bytes) = row_bytes.checked_mul(height as usize) else {
            return Ok(None);
        };

        let mut pixels = vec![0; total_bytes];
        for row_index in 0..height {
            let address = source
                .checked_add(
                    (row_index as u32)
                        .checked_mul(source_bpl as u32)
                        .ok_or(wie_util::WieError::AllocationFailure)?,
                )
                .ok_or(wie_util::WieError::AllocationFailure)?;
            let offset = row_index as usize * row_bytes;
            context.read_bytes(address, &mut pixels[offset..offset + row_bytes])?;
        }

        Ok(Some(Self { pixels, row_bytes }))
    }

    pub fn draw(&self, x: i32, y: i32, mut put: impl FnMut(i32, i32, Color)) {
        for (row_index, row) in self.pixels.chunks_exact(self.row_bytes).enumerate() {
            for (column, bytes) in row.chunks_exact(4).enumerate() {
                let rgb = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                put(x.wrapping_add(column as i32), y.wrapping_add(row_index as i32), Rgb8Pixel::to_color(rgb));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use wie_backend::canvas::{Clip, Color};
    use wie_util::Result;

    use crate::{
        api::graphics::{
            FrameBuffer,
            primitives::{fill_rect, put_pixel},
        },
        context::test::TestContext,
    };

    #[test]
    fn drawing_primitives_write_the_guest_framebuffer() -> Result<()> {
        let mut context = TestContext::new();
        let framebuffer = FrameBuffer::new(&mut context, 4, 4, 16)?;
        let clip = Clip {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        let red = Color {
            a: 0xff,
            r: 0xff,
            g: 0,
            b: 0,
        };

        fill_rect(&mut context, &framebuffer, 1, 1, 2, 2, red, clip)?;
        put_pixel(&mut context, &framebuffer, 0, 0, red, clip)?;

        let image = framebuffer.image(&mut context)?;
        assert_eq!(image.get_pixel(0, 0).r, 255);
        assert_eq!(image.get_pixel(1, 1).r, 255);
        assert_eq!(image.get_pixel(3, 3).r, 0);
        Ok(())
    }
}
