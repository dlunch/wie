use alloc::format;
use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable, cast_slice};

use wie_backend::canvas::{Canvas, Color, Image, ImageBufferCanvas, PixelType, Rgb565Pixel, VecImageBuffer};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteWrite, Result, WieError, read_generic, write_generic};

use crate::{
    Context, Method,
    display::{blit, read_bitmap_data},
    sdk::{EBADPARM, ECLASSNOTSUPPORT, ENOMEMORY, EUNSUPPORTED, SUCCESS},
};

const AEEIID_IBITMAP: u32 = 0x01001021;
const AEECLSID_DIB: u32 = 0x01001045;
pub const IDIB_COLORSCHEME_565: u8 = 16;

// IDIB: the IBitmap vtable pointer followed by public pixel-buffer members.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Dib {
    pub vt: u32,
    palette_map: u32,
    pub pixels: u32,
    palette: u32,
    transparent: u32,
    pub width: u16,
    pub height: u16,
    pub pitch: i16,
    palette_count: u16,
    depth: u8,
    color_scheme: u8,
    reserved: [u8; 6],
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Bitmap {
    dib: Dib,
    refs: u32,
    size: u32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct BitmapInfo {
    width: u32,
    height: u32,
    depth: u32,
}

impl Bitmap {
    // Rows are 32-bit aligned, and the pixel array follows the record in the same allocation.
    pub fn alloc(core: &mut ArmCore, vt: u32, width: u16, height: u16, depth: u8, color_scheme: u8) -> Result<Option<u32>> {
        let pitch = (u32::from(width) * u32::from(depth)).div_ceil(32) * 4;
        let size = pitch
            .checked_mul(u32::from(height))
            .and_then(|n| n.checked_add(size_of::<Bitmap>() as u32))
            .ok_or(WieError::AllocationFailure)?;
        let address = match Allocator::alloc(core, size) {
            Err(WieError::AllocationFailure) => return Ok(None),
            result => result?,
        };
        let pixels = address + size_of::<Bitmap>() as u32;
        let bitmap = Bitmap {
            dib: Dib {
                vt,
                pixels,
                width,
                height,
                pitch: pitch as i16,
                depth,
                color_scheme,
                ..Zeroable::zeroed()
            },
            refs: 1,
            size,
        };
        write_generic(core, address, bitmap)?;
        core.fill_bytes(pixels, 0, size - size_of::<Bitmap>() as u32)?;
        Ok(Some(address))
    }

    pub fn retain(core: &mut ArmCore, address: u32) -> Result<u32> {
        let ptr = address + offset_of!(Bitmap, refs) as u32;
        let refs = read_generic::<u32, _>(core, ptr)? + 1;
        write_generic(core, ptr, refs)?;
        Ok(refs)
    }

    pub fn release(core: &mut ArmCore, address: u32) -> Result<u32> {
        let ptr = address + offset_of!(Bitmap, refs) as u32;
        let refs = read_generic::<u32, _>(core, ptr)? - 1;
        write_generic(core, ptr, refs)?;
        if refs == 0 {
            let bitmap: Bitmap = read_generic(core, address)?;
            Allocator::free(core, address, bitmap.size)?;
        }
        Ok(refs)
    }
}

impl Dib {
    pub fn image(&self, core: &ArmCore) -> Result<VecImageBuffer<Rgb565Pixel>> {
        if self.depth != 16 {
            return Err(WieError::Unimplemented(format!("{}-bit BREW bitmap", self.depth)));
        }
        let width = usize::from(self.width);
        let height = usize::from(self.height);
        let stride = self.pitch as usize / size_of::<u16>();
        let mut raw = read_bitmap_data(core, self.pixels, stride as u32, height as u32)?;
        if stride != width {
            for y in 0..height {
                raw.copy_within(y * stride..y * stride + width, y * width);
            }
            raw.truncate(width * height);
        }
        Ok(VecImageBuffer::from_raw(width as u32, height as u32, raw))
    }

    pub fn canvas(&self, core: &ArmCore) -> Result<ImageBufferCanvas<VecImageBuffer<Rgb565Pixel>>> {
        Ok(ImageBufferCanvas::new(self.image(core)?))
    }

    pub fn write_image(&self, core: &mut ArmCore, image: &dyn Image) -> Result<()> {
        let row_bytes = usize::from(self.width) * size_of::<u16>();
        let raw = image.raw();
        if row_bytes == self.pitch as usize {
            return core.write_bytes(self.pixels, &raw);
        }
        for (y, row) in raw.chunks_exact(row_bytes).enumerate() {
            core.write_bytes(self.pixels + y as u32 * self.pitch as u32, row)?;
        }
        Ok(())
    }
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    query_interface,
    rgb_to_native,
    native_to_rgb,
    draw_pixel,
    get_pixel,
    set_pixels,
    draw_hscanline,
    fill_rect,
    blt_in,
    blt_out,
    get_info,
    create_compatible_bitmap,
    set_transparency_color,
    get_transparency_color,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_AddRef({this:#x})");
    Bitmap::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_Release({this:#x})");
    Bitmap::release(core, this)
}

async fn query_interface(core: &mut ArmCore, _: &mut Context, this: u32, id: u32, out: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_QueryInterface({this:#x}, {id:#x}, {out:#x})");
    if !matches!(id, AEEIID_IBITMAP | AEECLSID_DIB) {
        write_generic(core, out, 0u32)?;
        return Ok(ECLASSNOTSUPPORT);
    }
    Bitmap::retain(core, this)?;
    write_generic(core, out, this)?;
    Ok(SUCCESS)
}

async fn rgb_to_native(_: &mut ArmCore, _: &mut Context, this: u32, rgb: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_RGBToNative({this:#x}, {rgb:#x})");
    let [_, r, g, b] = rgb.to_le_bytes();
    Ok(Rgb565Pixel::from_color(Color { a: 255, r, g, b }).into())
}

async fn native_to_rgb(_: &mut ArmCore, _: &mut Context, this: u32, color: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_NativeToRGB({this:#x}, {color:#x})");
    let color = Rgb565Pixel::to_color(color as u16);
    Ok(u32::from_le_bytes([0, color.r, color.g, color.b]))
}

stub!(draw_pixel, "IBITMAP_DrawPixel", (this, x, y, color, operation), 0);

async fn get_pixel(core: &mut ArmCore, _: &mut Context, this: u32, x: u32, y: u32, out: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_GetPixel({this:#x}, {x:#x}, {y:#x}, {out:#x})");
    let dib: Dib = read_generic(core, this)?;
    if dib.depth != 16 {
        return Ok(EUNSUPPORTED);
    }
    if x >= u32::from(dib.width) || y >= u32::from(dib.height) {
        return Ok(EBADPARM);
    }
    let pixel: u16 = read_generic(core, dib.pixels + y * dib.pitch as u32 + x * size_of::<u16>() as u32)?;
    write_generic(core, out, u32::from(pixel))?;
    Ok(SUCCESS)
}

stub!(set_pixels, "IBITMAP_SetPixels", (this, count, points, color, operation), 0);
stub!(draw_hscanline, "IBITMAP_DrawHScanline", (this, y, x_min, x_max, color, operation), 0);
stub!(fill_rect, "IBITMAP_FillRect", (this, rect, color, operation), 0);

#[allow(clippy::too_many_arguments)]
async fn blt_in(
    core: &mut ArmCore,
    _: &mut Context,
    this: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    source: u32,
    src_x: u32,
    src_y: u32,
    operation: u32,
) -> Result<u32> {
    tracing::debug!("IBITMAP_BltIn({this:#x}, {x:#x}, {y:#x}, {width:#x}, {height:#x}, {source:#x}, {src_x:#x}, {src_y:#x}, {operation:#x})");
    let target: Dib = read_generic(core, this)?;
    let source: Dib = read_generic(core, source)?;
    let mut canvas = target.canvas(core)?;
    blit(
        &mut canvas,
        &source.image(core)?,
        (x as i32, y as i32),
        (src_x as i32, src_y as i32),
        ((width as i32).max(0) as u32, (height as i32).max(0) as u32),
        operation,
    );
    target.write_image(core, canvas.image())?;
    Ok(SUCCESS)
}

stub!(blt_out, "IBITMAP_BltOut", (this, x, y, width, height, target, src_x, src_y, operation), 0);

async fn get_info(core: &mut ArmCore, _: &mut Context, this: u32, info: u32, size: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_GetInfo({this:#x}, {info:#x}, {size:#x})");
    let dib: Dib = read_generic(core, this)?;
    let value = BitmapInfo {
        width: dib.width.into(),
        height: dib.height.into(),
        depth: dib.depth.into(),
    };
    core.write_bytes(info, &cast_slice(&[value])[..(size as usize).min(size_of::<BitmapInfo>())])?;
    Ok(SUCCESS)
}

async fn create_compatible_bitmap(core: &mut ArmCore, _: &mut Context, this: u32, out: u32, width: u32, height: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_CreateCompatibleBitmap({this:#x}, {out:#x}, {width:#x}, {height:#x})");
    let dib: Dib = read_generic(core, this)?;
    let Some(bitmap) = Bitmap::alloc(core, dib.vt, width as u16, height as u16, dib.depth, dib.color_scheme)? else {
        write_generic(core, out, 0u32)?;
        return Ok(ENOMEMORY);
    };
    write_generic(core, bitmap + offset_of!(Dib, transparent) as u32, dib.transparent)?;
    write_generic(core, out, bitmap)?;
    Ok(SUCCESS)
}

async fn set_transparency_color(core: &mut ArmCore, _: &mut Context, this: u32, color: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_SetTransparencyColor({this:#x}, {color:#x})");
    write_generic(core, this + offset_of!(Dib, transparent) as u32, color)?;
    Ok(SUCCESS)
}

async fn get_transparency_color(core: &mut ArmCore, _: &mut Context, this: u32, out: u32) -> Result<u32> {
    tracing::debug!("IBITMAP_GetTransparencyColor({this:#x}, {out:#x})");
    let dib: Dib = read_generic(core, this)?;
    write_generic(core, out, dib.transparent)?;
    Ok(SUCCESS)
}
