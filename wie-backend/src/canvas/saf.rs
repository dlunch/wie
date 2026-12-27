mod inflate;

use alloc::{boxed::Box, vec, vec::Vec};

use wie_util::{ByteRead, Result, WieError, read_generic};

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
}

impl Header {
    fn parse(mut records: &[u8]) -> Option<Self> {
        let mut dimensions = None;
        let mut steps = None;
        while !records.is_empty() {
            let &[tag, length] = records.split_off(..2)?.as_array()?;
            let data = records.split_off(..usize::from(length))?;
            match (tag, data) {
                (1, &[w, h, 8, ..]) if w != 0 && h != 0 && matches!(length, 8 | 10 | 12) && dimensions.is_none() => {
                    dimensions = Some((usize::from(w), usize::from(h)));
                }
                (2, [_, mode]) if mode & 0x60 == 0 => (),
                (3, &[count, _, _]) if count != 0 && steps.is_none() => steps = Some(count),
                (10, [hi, lo]) if [*hi, *lo] != [0, 0] => (),
                (0xff, [_, _]) => (),
                _ => return None,
            }
        }
        let (width, height) = dimensions?;
        Some(Self { width, height, steps })
    }
}

struct StoredImage {
    width: usize,
    key: u8,
    pixels: Vec<u8>,
}

fn read_step(header: &Header, images: &[Option<StoredImage>], step: &[u8], frame: &mut Option<Vec<u8>>) -> Option<()> {
    let (&[background, count], mut commands) = step.split_first_chunk()?;
    // Validate every step, but only paint the first one.
    let mut canvas = frame.is_none().then(|| frame.insert(vec![background; header.width * header.height]));
    for _ in 0..count {
        let (&[0, 5, index, 0, mode @ (0 | 2), x, y], rest) = commands.split_first_chunk()? else {
            return None;
        };
        commands = rest;
        let image = images.get(usize::from(index))?.as_ref()?;
        let (x, y) = (usize::from(x), usize::from(y));
        let Some(canvas) = &mut canvas else { continue };
        let width = image.width.min(header.width.saturating_sub(x));
        if width == 0 {
            continue;
        }
        for (dy, row) in image.pixels.chunks_exact(image.width).take(header.height.saturating_sub(y)).enumerate() {
            let start = (y + dy) * header.width + x;
            for (dst, &src) in canvas[start..start + width].iter_mut().zip(row) {
                if mode == 0 || src != image.key {
                    *dst = src;
                }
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
    let mut images: [Option<StoredImage>; 128] = core::array::from_fn(|_| None);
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
            let r = pixel >> 5;
            let g = (pixel >> 2) & 7;
            u32::from_be_bytes([255, (r << 5) | (r << 2) | (r >> 1), (g << 5) | (g << 2) | (g >> 1), (pixel & 3) * 85])
        })
        .collect();
    Some(VecImageBuffer::from_raw(header.width as u32, header.height as u32, colors))
}

pub fn decode_saf(data: &[u8]) -> Result<Box<dyn Image>> {
    let image = first_frame(data).ok_or_else(|| WieError::FatalError("Invalid or unsupported SAF image".into()))?;
    Ok(Box::new(image))
}

pub fn saf_size(reader: &dyn ByteRead, address: u32) -> Result<u32> {
    let [_, _, _, _, _, hi, lo]: [u8; 7] = read_generic(reader, address)?;
    Ok(u16::from_be_bytes([hi, lo]).into())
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
}
