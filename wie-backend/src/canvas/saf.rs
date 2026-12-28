mod inflate;

use alloc::{boxed::Box, vec, vec::Vec};
use core::array;

use bitflags::bitflags;

use wie_util::{Result, WieError};

use self::inflate::Tables;
use super::{ArgbPixel, Image, VecImageBuffer};

fn chunk<'a>(input: &mut &'a [u8]) -> Option<(u8, &'a [u8])> {
    let &[tag, hi, lo] = input.split_off(..3)?.as_array()?;
    Some((tag, input.split_off(..usize::from(u16::from_be_bytes([hi, lo])))?))
}

struct Header {
    width: usize,
    height: usize,
    steps: Option<u8>,
    palette: [[u8; 3]; 256],
}

impl Header {
    fn parse(mut records: &[u8]) -> Option<Self> {
        let mut dimensions = None;
        let mut steps = None;
        let mut palette = array::from_fn(|pixel| {
            let pixel = pixel as u8;
            let r = pixel >> 5;
            let g = (pixel >> 2) & 7;
            [(r << 5) | (r << 2) | (r >> 1), (g << 5) | (g << 2) | (g >> 1), (pixel & 3) * 85]
        });
        while !records.is_empty() {
            let &[tag, length] = records.split_off(..2)?.as_array()?;
            let data = records.split_off(..usize::from(length))?;
            match (tag, data) {
                (1, &[w, h, 8, ..]) if w != 0 && h != 0 && matches!(length, 8 | 10 | 12) && dimensions.is_none() => {
                    dimensions = Some((usize::from(w), usize::from(h)));
                }
                (2, [_, mode]) if mode & 0x40 == 0 => (),
                (3, &[count, _, _]) if count != 0 && steps.is_none() => steps = Some(count),
                // The 768 bytes of a palette wrap the one-byte record length to 0.
                (3, []) => palette = *records.split_off(..768)?.as_chunks().0.as_array()?,
                (10, [hi, lo]) if [*hi, *lo] != [0, 0] => (),
                (0xff, [_, _]) => (),
                _ => return None,
            }
        }
        let (width, height) = dimensions?;
        Some(Self {
            width,
            height,
            steps,
            palette,
        })
    }
}

struct StoredImage {
    width: usize,
    height: usize,
    key: u8,
    pixels: Vec<u8>,
}

bitflags! {
    #[derive(Clone, Copy, Debug)]
    struct PlacementFlags: u8 {
        const FLIP_VERTICAL = 0x10;
        const FLIP_HORIZONTAL = 0x20;
        const NEGATIVE_X = 0x80;
    }
}

fn read_step(header: &Header, images: &[Option<StoredImage>], step: &[u8], frame: &mut Option<Vec<u8>>) -> Option<()> {
    let (&[background, count], mut commands) = step.split_first_chunk()?;
    // Validate every step, but only paint the first one.
    let mut canvas = frame.is_none().then(|| frame.insert(vec![background; header.width * header.height]));
    for _ in 0..count {
        let &[tag, length] = commands.split_off(..2)?.as_array()?;
        let data = commands.split_off(..usize::from(length))?;
        if tag != 0 {
            // 0x21 ranks the stored images by area, which does not affect the picture.
            if tag != 0x21 {
                tracing::warn!("Unknown SAF step command {tag:#x}");
            }
            continue;
        }
        let &[index, flags, mode @ (0 | 2), x, y] = data else {
            return None;
        };
        let image = images.get(usize::from(index))?.as_ref()?;
        let flags = PlacementFlags::from_bits_retain(flags);
        if !PlacementFlags::all().contains(flags) {
            tracing::warn!("Unknown SAF placement flags {flags:?}");
        }
        let Some(canvas) = &mut canvas else { continue };
        let left = if flags.contains(PlacementFlags::NEGATIVE_X) {
            -isize::from(x)
        } else {
            isize::from(x)
        };
        let top = usize::from(y);
        for (offset, &pixel) in image.pixels.iter().enumerate() {
            let mut column = offset % image.width;
            let mut row = offset / image.width;
            if flags.contains(PlacementFlags::FLIP_HORIZONTAL) {
                column = image.width - 1 - column;
            }
            if flags.contains(PlacementFlags::FLIP_VERTICAL) {
                row = image.height - 1 - row;
            }
            let Some(x) = column.checked_add_signed(left) else { continue };
            let y = top + row;
            if x < header.width && y < header.height && (mode == 0 || pixel != image.key) {
                canvas[y * header.width + x] = pixel;
            }
        }
    }
    commands.is_empty().then_some(())
}

fn first_frame(mut data: &[u8]) -> Option<VecImageBuffer<ArgbPixel>> {
    let size = data.len();
    let &[b'S', b'A', b'F', 0, 1 | 2, hi, lo] = data.split_off(..7)?.as_array()? else {
        return None;
    };
    if usize::from(u16::from_be_bytes([hi, lo])) != size {
        return None;
    }
    let (7, &[hi, lo]) = chunk(&mut data)? else { return None };
    let header = Header::parse(data.split_off(..usize::from(u16::from_be_bytes([hi, lo])))?)?;
    let (0x0b, table) = chunk(&mut data)? else { return None };
    let tables = Tables::shared(table)?;
    let mut images: [Option<StoredImage>; 128] = array::from_fn(|_| None);
    let mut frame = None;
    let mut steps = 0u8;
    loop {
        match chunk(&mut data)? {
            (4, &[flags_index, w, h, 1, key]) if w != 0 && h != 0 && steps == 0 => {
                let index = usize::from(flags_index & 0x7f);
                if images[index].is_some() {
                    return None;
                }
                let length = u16::from_be_bytes(*data.split_off(..2)?.as_array()?);
                let pixels = tables.inflate(data.split_off(..usize::from(length))?, usize::from(w) * usize::from(h))?;
                images[index] = Some(StoredImage {
                    width: usize::from(w),
                    height: usize::from(h),
                    key,
                    pixels,
                });
            }
            (6, step) => {
                read_step(&header, &images, step, &mut frame)?;
                steps = steps.checked_add(1)?;
            }
            (8, []) if data.is_empty() && header.steps.is_none_or(|n| n == steps) => break,
            _ => return None,
        }
    }
    let colors = frame?
        .into_iter()
        .map(|pixel| {
            let [r, g, b] = header.palette[usize::from(pixel)];
            u32::from_be_bytes([255, r, g, b])
        })
        .collect();
    Some(VecImageBuffer::from_raw(header.width as u32, header.height as u32, colors))
}

pub fn decode_saf(data: &[u8]) -> Result<Box<dyn Image>> {
    let image = first_frame(data).ok_or_else(|| WieError::FatalError("Invalid or unsupported SAF image".into()))?;
    Ok(Box::new(image))
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use crate::canvas::decode_image;

    #[test]
    fn compose_saf_with_shared_huffman_codes() {
        let image = decode_image(include_bytes!("saf/placement.saf")).unwrap();
        assert_eq!((image.width(), image.height()), (3, 2));
        let pixels = image.colors().into_iter().map(|c| [c.a, c.r, c.g, c.b]).collect::<Vec<_>>();
        let background = [255, 36, 73, 170];
        assert_eq!(
            pixels,
            [background, [255, 255, 0, 255], background, background, [255, 0, 0, 0], [255, 0, 255, 0]]
        );
    }

    #[test]
    fn compose_saf_with_palette_and_transformed_images() {
        let image = decode_image(include_bytes!("saf/transforms.saf")).unwrap();
        assert_eq!((image.width(), image.height()), (5, 2));
        let pixels = image.colors().into_iter().map(|c| [c.r, c.g, c.b]).collect::<Vec<_>>();
        let [a, b, c, d] = [[10, 11, 12], [20, 21, 22], [30, 31, 32], [40, 41, 42]];
        // The stored image is a b / c d: its right column, then flipped vertically, then horizontally.
        assert_eq!(pixels, [b, c, d, b, a, d, a, b, d, c]);
    }
}
