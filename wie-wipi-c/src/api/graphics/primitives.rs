#![allow(clippy::too_many_arguments)]

use alloc::{string::String, vec, vec::Vec};

use wie_backend::canvas::{Color, Image, PixelType, Rgb8Pixel};
use wie_util::{Result, read_null_terminated_string_bytes};

use crate::WIPICContext;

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
            for (column, bytes) in row.as_chunks::<4>().0.iter().enumerate() {
                let rgb = u32::from_le_bytes(*bytes);
                put(x.wrapping_add(column as i32), y.wrapping_add(row_index as i32), Rgb8Pixel::to_color(rgb));
            }
        }
    }
}
