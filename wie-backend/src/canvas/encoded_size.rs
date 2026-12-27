use alloc::{format, string::ToString};

use bytemuck::{Pod, Zeroable};
use image::{ImageFormat, guess_format};

use wie_util::{ByteRead, Result, WieError, read_generic};

use super::{lbmp::lbmp_size, saf::saf_size};

#[repr(C, packed)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BmpFileHeader {
    magic: [u8; 2],
    file_size: u32,
    reserved: u32,
    data_offset: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BmpCoreHeader {
    header_size: u32,
    width: u16,
    height: u16,
    planes: u16,
    bits_per_pixel: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BmpInfoHeader {
    header_size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits_per_pixel: u16,
    compression: u32,
    data_size: u32,
}

const BMP_RLE8: u32 = 1;
const BMP_RLE4: u32 = 2;

const PNG_SIGNATURE_SIZE: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PngChunkHeader {
    data_length: [u8; 4],
    kind: [u8; 4],
}

const PNG_CHECKSUM_SIZE: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GifHeader {
    signature: [u8; 6],
    dimensions: [u8; 4],
    flags: u8,
    background: u8,
    aspect_ratio: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GifImageDescriptor {
    separator: u8,
    bounds: [u8; 8],
    flags: u8,
    minimum_code_size: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GifExtensionHeader {
    introducer: u8,
    label: u8,
}

const GIF_IMAGE_SEPARATOR: u8 = 0x2c;
const GIF_EXTENSION_INTRODUCER: u8 = 0x21;

const JPEG_MARKER_SIZE: u32 = 2;
const JPEG_RESTART_0: u8 = 0xd0;
const JPEG_RESTART_7: u8 = 0xd7;
const JPEG_END_OF_IMAGE: u8 = 0xd9;
const JPEG_START_OF_SCAN: u8 = 0xda;

/// Finds how many bytes the encoded image at `address` occupies from the image itself, up to `limit`.
pub fn encoded_image_size(reader: &dyn ByteRead, address: u32, limit: u32) -> Result<u32> {
    let magic: [u8; 8] = read_generic(reader, address)?;
    let size = if magic.starts_with(b"SAF\0") {
        saf_size(reader, address)?
    } else if magic.starts_with(b"LBMP") {
        lbmp_size(reader, address)?
    } else {
        match guess_format(&magic).map_err(|error| WieError::FatalError(error.to_string()))? {
            ImageFormat::Bmp => bmp_size(reader, address)?,
            ImageFormat::Png => png_size(reader, address, limit)?,
            ImageFormat::Gif => gif_size(reader, address, limit)?,
            ImageFormat::Jpeg => jpeg_size(reader, address, limit)?,
            format => return Err(WieError::FatalError(format!("Unsupported image format {format:?}"))),
        }
    };

    Ok(size.min(limit))
}

fn bmp_size(reader: &dyn ByteRead, address: u32) -> Result<u32> {
    // `file_size` is zero or wrong in some images, and decoders ignore it.
    let file: BmpFileHeader = read_generic(reader, address)?;
    let info_address = address + size_of::<BmpFileHeader>() as u32;
    let core: BmpCoreHeader = read_generic(reader, info_address)?;
    let (width, height, bits_per_pixel) = if core.header_size == size_of::<BmpCoreHeader>() as u32 {
        (u32::from(core.width), u32::from(core.height), core.bits_per_pixel)
    } else {
        let info: BmpInfoHeader = read_generic(reader, info_address)?;
        if matches!(info.compression, BMP_RLE8 | BMP_RLE4) {
            return Ok(file.data_offset.saturating_add(info.data_size));
        }
        (info.width.unsigned_abs(), info.height.unsigned_abs(), info.bits_per_pixel)
    };
    let row_size = width.saturating_mul(u32::from(bits_per_pixel)).div_ceil(u32::BITS) * size_of::<u32>() as u32;

    Ok(row_size.saturating_mul(height).saturating_add(file.data_offset))
}

fn png_size(reader: &dyn ByteRead, address: u32, limit: u32) -> Result<u32> {
    let mut size = PNG_SIGNATURE_SIZE;
    while size < limit {
        let chunk: PngChunkHeader = read_generic(reader, address + size)?;
        let framing_size = size_of::<PngChunkHeader>() as u32 + PNG_CHECKSUM_SIZE;
        size = size.saturating_add(u32::from_be_bytes(chunk.data_length)).saturating_add(framing_size);
        if chunk.kind == *b"IEND" {
            break;
        }
    }

    Ok(size)
}

fn gif_size(reader: &dyn ByteRead, address: u32, limit: u32) -> Result<u32> {
    let color_table_size = |flags: u8| if flags & 0x80 != 0 { 3 << ((flags & 7) + 1) } else { 0 };

    let header: GifHeader = read_generic(reader, address)?;
    let mut size = size_of::<GifHeader>() as u32 + color_table_size(header.flags);
    while size < limit {
        size += match read_generic(reader, address + size)? {
            GIF_IMAGE_SEPARATOR => {
                let image: GifImageDescriptor = read_generic(reader, address + size)?;
                size_of::<GifImageDescriptor>() as u32 + color_table_size(image.flags)
            }
            GIF_EXTENSION_INTRODUCER => size_of::<GifExtensionHeader>() as u32,
            // The trailer is a single byte.
            _ => return Ok(size + 1),
        };
        // Both kinds of block end in length-prefixed runs of data, the last of which is empty.
        while size < limit {
            let length: u8 = read_generic(reader, address + size)?;
            size += 1 + u32::from(length);
            if length == 0 {
                break;
            }
        }
    }

    Ok(size)
}

fn jpeg_size(reader: &dyn ByteRead, address: u32, limit: u32) -> Result<u32> {
    let mut size = JPEG_MARKER_SIZE;
    while size < limit {
        let [_, marker]: [u8; 2] = read_generic(reader, address + size)?;
        if marker == 0xff {
            // Any number of fill bytes may precede a marker.
            size += 1;
            continue;
        }
        size += JPEG_MARKER_SIZE;
        if marker == JPEG_END_OF_IMAGE {
            break;
        }
        size += u32::from(u16::from_be_bytes(read_generic(reader, address + size)?));
        if marker != JPEG_START_OF_SCAN {
            continue;
        }
        // Scan data has no length. It ends at the first marker other than an escaped 0xff and a restart.
        while size < limit {
            let [first, second]: [u8; 2] = read_generic(reader, address + size)?;
            if first == 0xff && !matches!(second, 0 | JPEG_RESTART_0..=JPEG_RESTART_7) {
                break;
            }
            size += 1;
        }
    }

    Ok(size)
}

#[cfg(test)]
mod tests {
    use alloc::{vec, vec::Vec};

    use image::{
        ExtendedColorType,
        codecs::{gif::GifEncoder, jpeg::JpegEncoder},
    };

    use wie_util::{ByteRead, Result, WieError};

    use crate::canvas::{ArgbPixel, VecImageBuffer, encode_bmp, encode_png};

    use super::encoded_image_size;

    const ADDRESS: u32 = 0x1000;

    struct Memory(Vec<u8>);

    impl ByteRead for Memory {
        fn read_bytes(&self, address: u32, result: &mut [u8]) -> Result<usize> {
            let start = (address - ADDRESS) as usize;
            let data = self.0.get(start..start + result.len()).ok_or(WieError::InvalidMemoryAccess(address))?;
            result.copy_from_slice(data);
            Ok(data.len())
        }
    }

    #[test]
    fn image_size_comes_from_the_image_when_the_limit_exceeds_it() {
        let source = VecImageBuffer::<ArgbPixel>::from_raw(5, 3, (0..15).map(|x| 0xff00_0000 | (x * 0x11_0703)).collect());
        let rgb = (0..45).collect::<Vec<u8>>();
        let mut gif = Vec::new();
        GifEncoder::new(&mut gif).encode(&rgb, 5, 3, ExtendedColorType::Rgb8).unwrap();
        let mut jpeg = Vec::new();
        JpegEncoder::new(&mut jpeg).encode(&rgb, 5, 3, ExtendedColorType::Rgb8).unwrap();
        let mut lbmp = b"LBMP".to_vec();
        for value in [2u32, 2, 9, 4, 1] {
            lbmp.extend(value.to_le_bytes());
        }
        lbmp.extend(vec![0; 4 * 3]);

        for encoded in [
            encode_png(&source).unwrap(),
            encode_bmp(&source, 0, 0, 5, 3).unwrap(),
            gif,
            jpeg,
            lbmp,
            include_bytes!("saf/placement.saf").to_vec(),
        ] {
            let size = encoded.len() as u32;
            assert_eq!(encoded_image_size(&Memory(encoded), ADDRESS, u32::MAX).unwrap(), size);
        }
    }
}
