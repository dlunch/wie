use alloc::{format, vec::Vec};
use core::mem::size_of;

use bytemuck::{AnyBitPattern, try_pod_read_unaligned};
use wie_backend::canvas::{Color, PixelType, Rgb8Pixel};
use wie_util::{Result, WieError};

#[repr(C)]
#[derive(Clone, Copy, AnyBitPattern)]
struct CompactDimensions {
    width: u8,
    height: u8,
    hot_x: i8,
    hot_y: i8,
}

#[repr(C)]
#[derive(Clone, Copy, AnyBitPattern)]
struct ExtendedDimensions {
    width: [u8; 2],
    height: [u8; 2],
    hot_x: [u8; 2],
    hot_y: [u8; 2],
}

pub struct Vdi<'a> {
    pub width: i32,
    pub height: i32,
    pub hot_x: i32,
    pub hot_y: i32,
    depth: usize,
    pixels: &'a [u8],
    palette: Vec<Color>,
}

const GRAY: [u32; 16] = [
    0xffffff, 0xc0c0c0, 0x808080, 0x000000, 0x00ff00, 0xffc0c0, 0xff8080, 0xff0000, 0xc0c0ff, 0x8080ff, 0x0000ff, 0xffc0ff, 0xff00ff, 0xc0ffff,
    0x00ffff, 0xffff00,
];

// Mobile C Programming Guide, Appendix E. Indices are part of the VDI format.
const MASTER: [u32; 182] = [
    0xffffff, 0xc0c0c0, 0x808080, 0x000000, 0x209020, 0xaeaeae, 0xaeae90, 0xaeae60, 0xaeae20, 0xae90ae, 0xae9090, 0xae9060, 0xae9020, 0xae60ae,
    0xae6090, 0xae6060, 0x000080, 0x0000c0, 0x0000ff, 0x004000, 0x004080, 0x0040c0, 0x0040ff, 0x008000, 0x008080, 0x0080c0, 0x0080ff, 0x00a000,
    0x00a080, 0x00a0c0, 0x00a0ff, 0x00c000, 0x00c080, 0x00c0c0, 0x00c0ff, 0x00e000, 0x00e080, 0x00e0c0, 0x00e0ff, 0x00f000, 0x00f080, 0x00f0c0,
    0x00f0ff, 0x00ff00, 0x00ff80, 0x00ffc0, 0x00ffff, 0x800000, 0x800080, 0x8000c0, 0x8000ff, 0x804000, 0x804080, 0x8040c0, 0x8040ff, 0x808000,
    0x8080c0, 0x8080ff, 0x80a000, 0x80a080, 0x80a0c0, 0x80a0ff, 0x80c000, 0x80c080, 0x80c0c0, 0x80c0ff, 0x80e000, 0x80e080, 0x80e0c0, 0x80e0ff,
    0x80f000, 0x80f080, 0x80f0c0, 0x80f0ff, 0x80ff00, 0x80ff80, 0x80ffc0, 0x80ffff, 0xc00000, 0xc00080, 0xc000c0, 0xc000ff, 0xc04000, 0xc04080,
    0xc040c0, 0xc040ff, 0xc08000, 0xc08080, 0xc080c0, 0xc080ff, 0xc0a000, 0xc0a080, 0xc0a0c0, 0xc0a0ff, 0xc0c000, 0xc0c080, 0xc0c0ff, 0xc0e000,
    0xc0e080, 0xc0e0c0, 0xc0e0ff, 0xc0f000, 0xc0f080, 0xc0f0c0, 0xc0f0ff, 0xc0ff00, 0xc0ff80, 0xc0ffc0, 0xc0ffff, 0xff0000, 0xff0080, 0xff00c0,
    0xff00ff, 0xff4000, 0xff4080, 0xff40c0, 0xff40ff, 0xff8000, 0xff8080, 0xff80c0, 0xff80ff, 0xffa000, 0xffa080, 0xffa0c0, 0xffa0ff, 0xffc000,
    0xffc080, 0xffc0c0, 0xffc0ff, 0xffe000, 0xffe080, 0xffe0c0, 0xffe0ff, 0xfff000, 0xfff080, 0xfff0c0, 0xfff0ff, 0xffff00, 0xffff80, 0xffffc0,
    0xae6020, 0xae20ae, 0xae2090, 0xae2060, 0xae2020, 0x90aeae, 0x90ae90, 0x90ae60, 0x90ae20, 0x9090ae, 0x909090, 0x909060, 0x909020, 0x9060ae,
    0x906090, 0x906060, 0x906020, 0x9020ae, 0x902090, 0x902060, 0x902020, 0x60aeae, 0x60ae90, 0x60ae60, 0x60ae20, 0x6090ae, 0x609090, 0x609060,
    0x609020, 0x6060ae, 0x606090, 0x606060, 0x606020, 0x6020ae, 0x602090, 0x602060, 0x602020, 0x20aeae, 0x20ae90, 0x20ae60, 0x20ae20, 0x2090ae,
];

/// The colour of a master palette index, or white for an index the palette does not define.
pub fn master_color(index: i32) -> Color {
    let raw = MASTER.get(index as usize).unwrap_or_else(|| {
        tracing::warn!("Undefined master palette index {index}");
        &MASTER[0]
    });
    Color {
        a: if index == 4 { 0 } else { 255 },
        ..Rgb8Pixel::to_color(*raw)
    }
}

pub fn nearest_index(color: Color) -> i32 {
    MASTER
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != 4)
        .min_by_key(|(_, rgb)| {
            let candidate = Rgb8Pixel::to_color(**rgb);
            i32::from(candidate.r.abs_diff(color.r)).pow(2)
                + i32::from(candidate.g.abs_diff(color.g)).pow(2)
                + i32::from(candidate.b.abs_diff(color.b)).pow(2)
        })
        .map_or(0, |(index, _)| index as i32)
}

fn dimensions(body: &[u8]) -> Option<(i32, i32, i32, i32, usize)> {
    if body.first()? & 0x80 == 0 {
        let (bytes, _) = body[1..].split_at_checked(size_of::<CompactDimensions>())?;
        let d: CompactDimensions = try_pod_read_unaligned(bytes).ok()?;
        Some((d.width.into(), d.height.into(), d.hot_x.into(), d.hot_y.into(), 1 + bytes.len()))
    } else {
        let (bytes, _) = body[1..].split_at_checked(size_of::<ExtendedDimensions>())?;
        let d: ExtendedDimensions = try_pod_read_unaligned(bytes).ok()?;
        Some((
            u16::from_le_bytes(d.width).into(),
            u16::from_le_bytes(d.height).into(),
            i16::from_le_bytes(d.hot_x).into(),
            i16::from_le_bytes(d.hot_y).into(),
            1 + bytes.len(),
        ))
    }
}

pub fn palette_color(body: &mut [u8], index: i32, value: Option<i32>) -> i32 {
    let Some((_, _, _, _, offset)) = dimensions(body) else { return -1 };
    let kind = body[0] & 0x7f;
    let count = match kind {
        2 | 5 => 2,
        3 | 6 => 4,
        7 => 16,
        _ => return -1,
    };
    if !(0..count).contains(&index) {
        return -1;
    }
    let packed = kind <= 3;
    let index = index as usize;
    let Some(entry) = body.get_mut(offset + if packed { index / 2 } else { index }) else {
        return -1;
    };
    let (mask, shift) = if packed { (15, 4 - 4 * (index % 2)) } else { (255, 0) };
    let Some(value) = value else {
        return i32::from((*entry >> shift) & mask);
    };
    let colors = if packed { GRAY.len() } else { MASTER.len() };
    if value as usize >= colors {
        return -1;
    }
    *entry = (*entry & !(mask << shift)) | ((value as u8) << shift);
    0
}

pub fn rgb_entry(body: &[u8], index: i32) -> Option<usize> {
    if !(9..=12).contains(&(body.first()? & 0x7f)) {
        return None;
    }
    let (_, _, _, _, offset) = dimensions(body)?;
    let count = *body.get(offset + 1)?;
    let count = if count == 0 { 256 } else { i32::from(count) };
    if !(0..count).contains(&index) {
        return None;
    }
    let start = offset + 2 + index as usize * 3;
    body.get(start..start + 3).map(|_| start)
}

impl<'a> Vdi<'a> {
    pub fn parse(body: &'a [u8], replacement: Option<&[i32]>, gamma: i32) -> Result<Option<Self>> {
        let invalid = || WieError::FatalError("Invalid VDI image".into());
        // Empty sprite slots occur as a compact image type followed only by zero width.
        if matches!(body, [2..=12, 0, ..]) {
            return Ok(None);
        }
        let (width, height, hot_x, hot_y, offset) = dimensions(body).ok_or_else(invalid)?;
        if width == 0 || height == 0 {
            return Ok(None);
        }
        let kind = body[0] & 0x7f;
        let data = &body[offset..];
        let depth = match kind {
            2 | 5 | 9 => 1,
            3 | 6 | 10 => 2,
            4 | 7 | 11 => 4,
            8 | 12 => 8,
            _ => return Err(WieError::Unimplemented(format!("VDI image type {kind}"))),
        };
        let (palette_size, pixels) = match kind {
            2 | 3 => (1 << depth, data.get((1 << depth) / 2..)),
            4 => (16, Some(data)),
            5..=7 => (1 << depth, data.get(1 << depth..)),
            8 => (MASTER.len(), Some(data)),
            _ => {
                let count = *data.get(1).ok_or_else(invalid)? as usize;
                let count = if count == 0 { 256 } else { count };
                if data[0] > 1 || count > (1 << depth) {
                    return Err(invalid());
                }
                (count, data.get(2 + 3 * count..))
            }
        };
        let pixels = pixels.ok_or_else(invalid)?;
        let count = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(depth))
            .ok_or_else(invalid)?;
        if count.div_ceil(8) > pixels.len() {
            return Err(invalid());
        }
        let mut palette = Vec::with_capacity(palette_size);
        for index in 0..palette_size {
            let mut color = if kind >= 9 {
                let rgb = &data[2 + index * 3..];
                Color {
                    a: if index == 0 && data[0] == 1 { 0 } else { 255 },
                    r: rgb[0],
                    g: rgb[1],
                    b: rgb[2],
                }
            } else {
                let entry = |offset: usize| match replacement {
                    Some(palette) => palette.get(offset + 1).copied().ok_or_else(invalid),
                    None => Ok(i32::from(data[offset])),
                };
                let selector = match kind {
                    2 | 3 => (entry(index / 2)? >> (4 - 4 * (index % 2))) & 15,
                    5..=7 => entry(index)?,
                    // GRAY4 and COLOR8 address the master palette directly (PRG §13.3).
                    _ => index as i32,
                };
                if kind <= 4 {
                    let rgb = GRAY[selector as usize];
                    Color {
                        a: if selector == 4 { 0 } else { 255 },
                        ..Rgb8Pixel::to_color(rgb)
                    }
                } else {
                    master_color(selector)
                }
            };
            if gamma != 3 {
                let adjust = |value: u8| {
                    if gamma < 3 {
                        255 - (i32::from(255 - value) * gamma / 3) as u8
                    } else {
                        (i32::from(value) * (6 - gamma) / 3) as u8
                    }
                };
                color.r = adjust(color.r);
                color.g = adjust(color.g);
                color.b = adjust(color.b);
            }
            palette.push(color);
        }
        Ok(Some(Self {
            width,
            height,
            hot_x,
            hot_y,
            depth,
            pixels,
            palette,
        }))
    }

    pub fn pixel(&self, x: i32, y: i32) -> Result<Color> {
        let bit = (y as usize * self.width as usize + x as usize) * self.depth;
        let code = self.pixels[bit / 8] >> (8 - self.depth - bit % 8);
        let index = usize::from(code) & ((1 << self.depth) - 1);
        self.palette
            .get(index)
            .copied()
            .ok_or_else(|| WieError::FatalError(format!("Invalid VDI palette index {index}")))
    }
}

#[cfg(test)]
mod tests {
    use super::{Vdi, palette_color};

    #[test]
    fn changing_a_packed_palette_color_preserves_the_adjacent_pixel_color() {
        let mut image = [2, 2, 1, 0, 0, 0x30, 0x40];
        assert_eq!(palette_color(&mut image, 1, Some(1)), 0);
        let vdi = Vdi::parse(&image, None, 3).unwrap().unwrap();
        assert_eq!(vdi.pixel(0, 0).unwrap().r, 0);
        assert_eq!(vdi.pixel(1, 0).unwrap().r, 0xc0);
    }

    #[test]
    fn a_gray_replacement_palette_packs_two_colors_per_cell() {
        let image = [3, 4, 1, 0, 0, 0x02, 0x40, 0b00_01_10_11];
        let vdi = Vdi::parse(&image, Some(&[3, 0x03, 0x40]), 3).unwrap().unwrap();
        assert_eq!(vdi.pixel(0, 0).unwrap().r, 0xff);
        assert_eq!(vdi.pixel(1, 0).unwrap().r, 0);
        assert_eq!(vdi.pixel(2, 0).unwrap().a, 0);
        assert_eq!(vdi.pixel(3, 0).unwrap().r, 0xff);
    }
}
