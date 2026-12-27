use alloc::{boxed::Box, string::String, vec::Vec};
use core::mem::{offset_of, size_of, swap};

use bytemuck::{Pod, Zeroable, cast_slice_mut};

use wie_backend::{
    System,
    canvas::{
        Canvas, Clip, Color, FONT_SIZE, Image, ImageBufferCanvas, PixelType, Rasterizer, Rgb565Pixel, TextAlignment, VecImageBuffer, decode_image,
        string_width,
    },
};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, Result, WieError, read_generic, write_generic};

use crate::{
    BITMAP, Context, Method, Object,
    bitmap::{self, Bitmap, Dib, IDIB_COLORSCHEME_565},
    helpers,
    sdk::{ENOMEMORY, EUNSUPPORTED, Rect, SUCCESS},
    shell::Shell,
};

const RGB_NONE: u32 = u32::MAX;
const RGB_WHITE: u32 = 0xffffff00;
const CLR_TEXT: usize = 1;
const CLR_BACKGROUND: usize = 2;
const CLR_FRAME: usize = 3;
const RECT_FRAME: u32 = 1;
const RECT_FILL: u32 = 2;
const RECT_INVERT: u32 = 4;
const AEECLSID_WINBMP: u32 = 0x01004001;
const IDF_ALIGN_LEFT: u32 = 0x10;
const IDF_ALIGN_CENTER: u32 = 0x20;
const IDF_ALIGN_RIGHT: u32 = 0x40;
const IDF_ALIGNHORZ_MASK: u32 = 0xf0;
const IDF_ALIGN_TOP: u32 = 0x100;
const IDF_ALIGN_MIDDLE: u32 = 0x200;
const IDF_ALIGN_BOTTOM: u32 = 0x400;
const IDF_ALIGNVERT_MASK: u32 = 0xf00;
const IDF_TEXT_UNDERLINE: u32 = 0x2000;
const IDF_TEXT_INVERTED: u32 = 0x4000;
const IDF_TEXT_TRANSPARENT: u32 = 0x8000;
const AEE_FT_NONE: u32 = 0;
const AEE_FT_EMPTY: u32 = 1;
const AEE_FT_3D_EMPTY: u32 = 2;
const AEE_FT_RAISED: u32 = 3;
const AEE_FT_LOWERED: u32 = 4;
const AEE_FT_TAB_BOTTOM: u32 = 8;
const AEE_FT_TAB_TOP: u32 = 10;
const AEE_RO_OR: u32 = 0;
const AEE_RO_XOR: u32 = 1;
pub const AEE_RO_COPY: u32 = 2;
const AEE_RO_NOT: u32 = 3;
const AEE_RO_MASK: u32 = 4;
const AEE_RO_MERGENOT: u32 = 5;
const AEE_RO_MASKNOT: u32 = 6;
const AEE_RO_TRANSPARENT: u32 = 7;
const RGB565_MASK_COLOR: u16 = 0xf81f;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Display {
    object: Object,
    colors: [u32; 17],
    pub destination: u32,
    reserved: [u32; 3],
    // BREW 2.x direct-LCD clients read the width at offset 0x5c and the device IDIB at 0x60, then pixels from its pBmp.
    width: u16,
    reserved2: u16,
    pub device_bitmap: u32,
    reserved3: [u32; 3],
    // Direct-LCD clients load this field at offset 0x70, then read width at +4 and pixels at +12.
    bitmap: u32,
    lcd: ScreenBitmap,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct ScreenBitmap {
    reserved: u32,
    width: u16,
    height: u16,
    reserved2: u32,
    pixels: u32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct ImageInfo {
    width: u16,
    height: u16,
    colors: u16,
    animated: u8,
    padding: u8,
    frame_width: u16,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct DeviceBitmap {
    dib: Dib,
    // KTF native drawing code writes the RGB565 plane directly at byte 52.
    reserved: [u32; 4],
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C, packed)]
struct BitmapFileHeader {
    signature: [u8; 2],
    length: u32,
    reserved: u32,
    pixel_offset: u32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C, packed)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits_per_pixel: u16,
    compression: u32,
}

pub fn record_size<H, P>(width: u32, height: u32) -> Result<u32> {
    width
        .checked_mul(height)
        .and_then(|n| n.checked_mul(size_of::<P>() as u32))
        .and_then(|n| n.checked_add(size_of::<H>() as u32))
        .ok_or(WieError::AllocationFailure)
}

pub fn read_bitmap_data<P: Pod>(core: &ArmCore, address: u32, width: u32, height: u32) -> Result<Vec<P>> {
    let bytes = record_size::<(), P>(width, height)?;
    let count = bytes as usize / size_of::<P>();
    let mut raw = Vec::new();
    while raw.len() < count {
        let pos = raw.len();
        raw.resize((pos + 4096).min(count), P::zeroed());
        let offset = (pos * size_of::<P>()) as u32;
        core.read_bytes(
            address.checked_add(offset).ok_or(WieError::InvalidMemoryAccess(address))?,
            cast_slice_mut(&mut raw[pos..]),
        )?;
    }
    Ok(raw)
}

pub fn new(core: &mut ArmCore, system: &System, vtable: u32, bitmap_vt: u32) -> Result<u32> {
    let screen = system.platform().screen();
    let width = u16::try_from(screen.width()).map_err(|_| WieError::AllocationFailure)?;
    let height = u16::try_from(screen.height()).map_err(|_| WieError::AllocationFailure)?;
    let device_bitmap = bitmap::new(core, bitmap_vt, width, height, 16, IDIB_COLORSCHEME_565)?.ok_or(WieError::AllocationFailure)?;
    // The display holds one reference as its device bitmap and one as its destination.
    Bitmap::retain(core, device_bitmap)?;
    let dib: Dib = read_generic(core, device_bitmap)?;
    let address = Allocator::alloc(core, size_of::<Display>() as u32)?;
    let display = Display {
        object: Object { vt: vtable, refs: 1 },
        destination: device_bitmap,
        reserved: [0; 3],
        width,
        reserved2: 0,
        device_bitmap,
        reserved3: [0; 3],
        bitmap: address + offset_of!(Display, lcd) as u32,
        lcd: ScreenBitmap {
            reserved: 0,
            width,
            height,
            reserved2: 0,
            pixels: dib.pixels,
        },
        colors: [
            0, 0, RGB_WHITE, 0, 0, RGB_WHITE, RGB_WHITE, 0, 0, RGB_WHITE, RGB_WHITE, RGB_WHITE, 0, 0xc0c0c000, 0x80808000, RGB_WHITE, 0,
        ],
    };
    write_generic(core, address, display)?;
    core.fill_bytes(dib.pixels, 0xff, dib.pitch as u32 * u32::from(height))?;
    Ok(address)
}

impl Display {
    pub fn canvas(&self, core: &ArmCore) -> Result<ImageBufferCanvas<VecImageBuffer<Rgb565Pixel>>> {
        Ok(ImageBufferCanvas::new(read_generic::<Dib, _>(core, self.destination)?.image(core)?))
    }

    pub fn write_image(&self, core: &mut ArmCore, image: &dyn Image) -> Result<()> {
        read_generic::<Dib, _>(core, self.destination)?.write_image(core, image)
    }

    pub fn release(core: &mut ArmCore, address: u32) -> Result<u32> {
        let refs = Object::release(core, address)?;
        if refs == 0 {
            let display: Display = read_generic(core, address)?;
            Bitmap::release(core, display.destination)?;
            Bitmap::release(core, display.device_bitmap)?;
            Allocator::free(core, address, size_of::<Display>() as u32)?;
        }
        Ok(refs)
    }

    fn rect(&self, core: &ArmCore, ptr: u32) -> Result<Clip> {
        if ptr == 0 {
            let destination: Dib = read_generic(core, self.destination)?;
            return Ok(Clip {
                x: 0,
                y: 0,
                width: destination.width.into(),
                height: destination.height.into(),
            });
        }
        Ok(read_generic::<Rect, _>(core, ptr)?.into())
    }

    fn color(&self, value: u32, default: usize) -> Color {
        let rgb = match value {
            RGB_NONE => self.colors[default],
            1..=16 => self.colors[value as usize],
            _ => value,
        };
        let [_, r, g, b] = rgb.to_le_bytes();
        Color { a: 255, r, g, b }
    }
}

fn load_bitmap(core: &ArmCore, address: u32) -> Result<Option<Box<dyn Image>>> {
    if address == 0 {
        return Ok(None);
    }
    let file: BitmapFileHeader = read_generic(core, address)?;
    if &file.signature != b"BM" {
        return Ok(None);
    }
    let header: BitmapInfoHeader = read_generic(core, address + size_of::<BitmapFileHeader>() as u32)?;
    // Some apps synthesize BMPs from a fixed header template, retaining its original bfSize.
    let size = if header.size >= 40 && header.compression == 0 {
        if header.width <= 0 || header.height == 0 || !matches!(header.bits_per_pixel, 1 | 4 | 8 | 16 | 24 | 32) {
            return Ok(None);
        }
        let stride = (u64::from(header.width.unsigned_abs()) * u64::from(header.bits_per_pixel)).div_ceil(32) * 4;
        let end = u64::from(file.pixel_offset) + stride * u64::from(header.height.unsigned_abs());
        let Ok(size) = u32::try_from(end) else { return Ok(None) };
        size
    } else {
        file.length
    };
    let declared = file.length;
    tracing::trace!("Windows bitmap {address:#x}, stored length {declared}, decoded extent {size}");
    let data = read_bitmap_data::<u8>(core, address, size, 1)?;
    Ok(decode_image(&data).ok())
}

// Sources are Windows BMP images or IDIB records, which IBitmap objects and CONVERTBMP results start with.
fn read_device_bitmap(core: &ArmCore, address: u32) -> Result<Option<Box<dyn Image>>> {
    if address == 0 {
        return Ok(None);
    }
    if read_generic::<[u8; 2], _>(core, address)? == *b"BM" {
        return load_bitmap(core, address);
    }
    Ok(Some(Box::new(read_generic::<Dib, _>(core, address)?.image(core)?)))
}

pub fn convert_bmp(core: &mut ArmCore, shell: u32, class: u32, src: u32, info: u32, realloc: u32) -> Result<u32> {
    if realloc != 0 {
        write_generic(core, realloc, 0u8)?;
    }
    if class != AEECLSID_WINBMP {
        return Ok(0);
    }
    let Some(image) = load_bitmap(core, src)? else { return Ok(0) };
    let width = image.width();
    let height = image.height();
    let (Ok(width), Ok(height)) = (u16::try_from(width), u16::try_from(height)) else {
        return Ok(0);
    };
    let state: Shell = read_generic(core, shell)?;
    let Some(mut dib) = Dib::new(state.tables[BITMAP as usize], width, height, 16, IDIB_COLORSCHEME_565) else {
        return Ok(0);
    };
    let address = helpers::malloc(core, shell, size_of::<DeviceBitmap>() as u32 + dib.pixels_size())?;
    if address == 0 {
        return Ok(0);
    }
    dib.pixels = address + size_of::<DeviceBitmap>() as u32;
    write_generic(core, address, DeviceBitmap { dib, reserved: [0; 4] })?;
    let pixels = image.colors().into_iter().map(Rgb565Pixel::from_color).collect();
    dib.write_image(core, &VecImageBuffer::<Rgb565Pixel>::from_raw(width.into(), height.into(), pixels))?;
    tracing::debug!("Converted bitmap {src:#x} to {address:#x}, {width}x{height} RGB565");
    if realloc != 0 {
        write_generic(core, realloc, 1u8)?;
    }
    if info != 0 {
        let header: BitmapInfoHeader = read_generic(core, src + size_of::<BitmapFileHeader>() as u32)?;
        write_generic(
            core,
            info,
            ImageInfo {
                width,
                height,
                colors: 1u16.checked_shl(header.bits_per_pixel as u32).unwrap_or(0),
                animated: 0,
                padding: 0,
                frame_width: width,
            },
        )?;
    }
    Ok(address)
}

fn paint_rect(canvas: &mut dyn Canvas, rect: Clip, border: Color, fill: Color, flags: u32) {
    if flags & RECT_INVERT != 0 {
        canvas.invert_rect(rect.x, rect.y, rect.width, rect.height, rect);
        return;
    }
    if flags & RECT_FILL != 0 {
        canvas.fill_rect(rect.x, rect.y, rect.width, rect.height, fill, rect);
    }
    if flags & RECT_FRAME != 0 {
        canvas.draw_rect(rect.x, rect.y, rect.width, rect.height, border, rect);
    }
}

pub fn blit(canvas: &mut dyn Canvas, source: &dyn Image, dest: (i32, i32), origin: (i32, i32), size: (u32, u32), operation: u32) {
    let w = size.0.min(source.width());
    let height = size.1.min(source.height());
    let (dx, dy) = (i64::from(dest.0), i64::from(dest.1));
    let (sx, sy) = (i64::from(origin.0), i64::from(origin.1));
    let clip = Clip {
        x: 0,
        y: 0,
        width: canvas.width(),
        height: canvas.height(),
    };
    if operation == AEE_RO_COPY {
        canvas.draw(dest.0, dest.1, w, height, source, origin.0, origin.1, clip);
        return;
    }
    let x_range = 0.max(-dx).max(-sx)..i64::from(w).min(i64::from(clip.width) - dx).min(i64::from(source.width()) - sx);
    let y_range = 0.max(-dy).max(-sy)..i64::from(height).min(i64::from(clip.height) - dy).min(i64::from(source.height()) - sy);
    for y in y_range {
        for x in x_range.clone() {
            let color = source.get_pixel((sx + x) as i32, (sy + y) as i32);
            let src = Rgb565Pixel::from_color(color);
            let (x, y) = ((dx + x) as i32, (dy + y) as i32);
            let dst = Rgb565Pixel::from_color(canvas.image().get_pixel(x, y));
            let value = match operation {
                AEE_RO_OR => dst | src,
                AEE_RO_XOR => dst ^ src,
                AEE_RO_NOT => !src,
                AEE_RO_MASK | AEE_RO_TRANSPARENT if color.a == 0 || src == RGB565_MASK_COLOR => continue,
                AEE_RO_MASK | AEE_RO_TRANSPARENT => src,
                AEE_RO_MERGENOT => dst | !src,
                AEE_RO_MASKNOT => dst & !src,
                _ => return,
            };
            canvas.put_pixel(x, y, Rgb565Pixel::to_color(value), clip);
        }
    }
}

fn read_text(core: &ArmCore, ptr: u32, count: i32) -> Result<String> {
    let mut units = Vec::new();
    while count < 0 || units.len() < count as usize {
        let ch = read_generic::<u16, _>(core, ptr.wrapping_add((units.len() * size_of::<u16>()) as u32))?;
        if ch == 0 {
            break;
        }
        units.push(ch);
    }
    Ok(helpers::decode_wide(&units))
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    get_font_metrics,
    measure_text_ex,
    draw_text,
    draw_rect,
    bit_blt,
    update,
    set_annunciators,
    backlight,
    set_color,
    get_symbol,
    draw_frame,
    create_dib_bitmap,
    set_destination,
    get_destination,
    get_device_bitmap,
    set_font,
    set_clip_rect,
    get_clip_rect,
    clone,
    make_default,
    is_enabled,
    notify_enable,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDISPLAY_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDISPLAY_Release({this:#x})");
    Display::release(core, this)
}

async fn get_font_metrics(core: &mut ArmCore, _: &mut Context, this: u32, font: u32, ascent: u32, descent: u32) -> Result<u32> {
    tracing::debug!("IDISPLAY_GetFontMetrics({this:#x}, {font:#x}, {ascent:#x}, {descent:#x})");
    if ascent != 0 {
        write_generic(core, ascent, FONT_SIZE as u32)?;
    }
    if descent != 0 {
        write_generic(core, descent, 2u32)?;
    }
    Ok(FONT_SIZE as u32 + 2)
}

#[allow(clippy::too_many_arguments)]
async fn measure_text_ex(
    core: &mut ArmCore,
    ctx: &mut Context,
    this: u32,
    font: u32,
    text: u32,
    len: u32,
    max_width: u32,
    fits_ptr: u32,
) -> Result<u32> {
    tracing::debug!("IDISPLAY_MeasureTextEx({this:#x}, {font:#x}, {text:#x}, {len:#x}, {max_width:#x}, {fits_ptr:#x})");
    let text = read_text(core, text, len as i32)?;
    let font = ctx.system.platform().font();
    let mut width = 0.0;
    let mut fits = 0u32;
    for ch in text.chars() {
        let mut buf = [0; 4];
        let next = width + string_width(font, ch.encode_utf8(&mut buf), FONT_SIZE);
        if max_width as i32 > 0 && next > max_width as f32 {
            break;
        }
        width = next;
        fits += ch.len_utf16() as u32;
    }
    if fits_ptr != 0 {
        write_generic(core, fits_ptr, fits)?;
    }
    Ok(width as u32)
}

#[allow(clippy::too_many_arguments)]
async fn draw_text(
    core: &mut ArmCore,
    ctx: &mut Context,
    this: u32,
    font: u32,
    text: u32,
    len: u32,
    x: u32,
    y: u32,
    background: u32,
    flags: u32,
) -> Result<u32> {
    tracing::debug!("IDISPLAY_DrawText({this:#x}, {font:#x}, {text:#x}, {len:#x}, {x:#x}, {y:#x}, {background:#x}, {flags:#x})");
    let display: Display = read_generic(core, this)?;
    let mut canvas = display.canvas(core)?;
    let rect = display.rect(core, background)?;
    let text = read_text(core, text, len as i32)?;
    let font = ctx.system.platform().font();
    let width = string_width(font, &text, FONT_SIZE) as i32;
    let height = FONT_SIZE as i32 + 2;
    let x = match flags & IDF_ALIGNHORZ_MASK {
        IDF_ALIGN_LEFT => rect.x,
        IDF_ALIGN_CENTER => rect.x + (rect.width as i32 - width) / 2,
        IDF_ALIGN_RIGHT => rect.x + rect.width as i32 - width,
        _ => x as i32,
    };
    let y = match flags & IDF_ALIGNVERT_MASK {
        IDF_ALIGN_TOP => rect.y,
        IDF_ALIGN_MIDDLE => rect.y + (rect.height as i32 - height) / 2,
        IDF_ALIGN_BOTTOM => rect.y + rect.height as i32 - height,
        _ => y as i32,
    };
    let mut foreground = display.color(RGB_NONE, CLR_TEXT);
    let mut fill = display.color(RGB_NONE, CLR_BACKGROUND);
    paint_rect(&mut canvas, rect, display.color(RGB_NONE, CLR_FRAME), fill, flags);
    if flags & IDF_TEXT_INVERTED != 0 {
        swap(&mut foreground, &mut fill);
    }
    if flags & IDF_TEXT_TRANSPARENT == 0 {
        canvas.fill_rect(x, y, width as u32, height as u32, fill, rect);
    }
    canvas.draw_text(font, &text, x, y, TextAlignment::Left, foreground, rect);
    if flags & IDF_TEXT_UNDERLINE != 0 {
        canvas.fill_rect(x, y + height - 1, width as u32, 1, foreground, rect);
    }
    display.write_image(core, canvas.image())?;
    Ok(SUCCESS)
}

async fn draw_rect(core: &mut ArmCore, _: &mut Context, this: u32, rect: u32, frame: u32, fill: u32, flags: u32) -> Result<()> {
    tracing::debug!("IDISPLAY_DrawRect({this:#x}, {rect:#x}, {frame:#x}, {fill:#x}, {flags:#x})");
    let display: Display = read_generic(core, this)?;
    if rect == 0 && flags & RECT_FILL == 0 {
        return Ok(());
    }
    let mut canvas = display.canvas(core)?;
    paint_rect(
        &mut canvas,
        display.rect(core, rect)?,
        display.color(frame, CLR_FRAME),
        display.color(fill, CLR_BACKGROUND),
        flags,
    );
    display.write_image(core, canvas.image())
}

#[allow(clippy::too_many_arguments)]
async fn bit_blt(
    core: &mut ArmCore,
    _: &mut Context,
    this: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    bitmap: u32,
    src_x: u32,
    src_y: u32,
    operation: u32,
) -> Result<()> {
    tracing::debug!("IDISPLAY_BitBlt({this:#x}, {x:#x}, {y:#x}, {width:#x}, {height:#x}, {bitmap:#x}, {src_x:#x}, {src_y:#x}, {operation:#x})");
    let display: Display = read_generic(core, this)?;
    let Some(source) = read_device_bitmap(core, bitmap)? else {
        return Ok(());
    };
    let mut canvas = display.canvas(core)?;
    blit(
        &mut canvas,
        &*source,
        (x as i32, y as i32),
        (src_x as i32, src_y as i32),
        (width, height),
        operation,
    );
    display.write_image(core, canvas.image())
}

async fn update(core: &mut ArmCore, ctx: &mut Context, this: u32, defer: u32) -> Result<()> {
    tracing::debug!("IDISPLAY_Update({this:#x}, {defer:#x})");
    let display: Display = read_generic(core, this)?;
    // Since BREW 2.1, Update does nothing while drawing targets an offscreen bitmap.
    if display.destination != display.device_bitmap {
        return Ok(());
    }
    let image = read_generic::<Dib, _>(core, display.device_bitmap)?.image(core)?;
    ctx.system.platform().screen().paint(&image);
    Ok(())
}

stub!(set_annunciators, "IDISPLAY_SetAnnunciators", (this, value, mask));

stub!(backlight, "IDISPLAY_Backlight", (this, on));

async fn set_color(core: &mut ArmCore, _: &mut Context, this: u32, item: u32, rgb: u32) -> Result<u32> {
    tracing::debug!("IDISPLAY_SetColor({this:#x}, {item:#x}, {rgb:#x})");
    let mut display: Display = read_generic(core, this)?;
    let Some(&old) = display.colors.get(item as usize) else {
        return Ok(RGB_NONE);
    };
    if (1..=3).contains(&item) && rgb != RGB_NONE {
        display.colors[item as usize] = if (1..=16).contains(&rgb) { display.colors[rgb as usize] } else { rgb };
        write_generic(core, this, display)?;
    }
    Ok(old)
}

stub!(get_symbol, "IDISPLAY_GetSymbol", (this, symbol, font), 0);

async fn draw_frame(core: &mut ArmCore, _: &mut Context, this: u32, rect_ptr: u32, frame_style: u32, fill: u32) -> Result<u32> {
    tracing::debug!("IDISPLAY_DrawFrame({this:#x}, {rect_ptr:#x}, {frame_style:#x}, {fill:#x})");
    let inset: i16 = match frame_style {
        AEE_FT_NONE => 0,
        AEE_FT_3D_EMPTY | AEE_FT_RAISED | AEE_FT_LOWERED => 2,
        _ => 1,
    };
    if rect_ptr == 0 {
        return Ok(inset as u32);
    }
    let display: Display = read_generic(core, this)?;
    let mut canvas = display.canvas(core)?;
    let mut rect: Rect = read_generic(core, rect_ptr)?;
    let frame = display.color(RGB_NONE, CLR_FRAME);
    for _ in 0..inset {
        if !matches!(frame_style, AEE_FT_EMPTY | AEE_FT_3D_EMPTY | AEE_FT_TAB_BOTTOM | AEE_FT_TAB_TOP) {
            let clip = display.rect(core, 0)?;
            canvas.draw_rect(rect.x.into(), rect.y.into(), rect.dx.max(0) as u32, rect.dy.max(0) as u32, frame, clip);
        }
        rect.x += 1;
        rect.y += 1;
        rect.dx = (rect.dx - 2).max(0);
        rect.dy = (rect.dy - 2).max(0);
    }
    write_generic(core, rect_ptr, rect)?;
    if fill != RGB_NONE {
        let clip = display.rect(core, rect_ptr)?;
        canvas.fill_rect(clip.x, clip.y, clip.width, clip.height, display.color(fill, CLR_BACKGROUND), clip);
    }
    display.write_image(core, canvas.image())?;
    Ok(inset as u32)
}

async fn create_dib_bitmap(core: &mut ArmCore, _: &mut Context, this: u32, out: u32, depth: u32, width: u32, height: u32) -> Result<u32> {
    tracing::debug!("IDISPLAY_CreateDIBitmap({this:#x}, {out:#x}, {depth:#x}, {width:#x}, {height:#x})");
    let display: Display = read_generic(core, this)?;
    let vt = read_generic::<Dib, _>(core, display.device_bitmap)?.vt;
    let Some(bitmap) = bitmap::new(core, vt, width as u16, height as u16, depth as u8, 0)? else {
        write_generic(core, out, 0u32)?;
        return Ok(ENOMEMORY);
    };
    write_generic(core, out, bitmap)?;
    Ok(SUCCESS)
}

async fn set_destination(core: &mut ArmCore, _: &mut Context, this: u32, bitmap: u32) -> Result<u32> {
    tracing::debug!("IDISPLAY_SetDestination({this:#x}, {bitmap:#x})");
    let mut display: Display = read_generic(core, this)?;
    let bitmap = if bitmap == 0 { display.device_bitmap } else { bitmap };
    Bitmap::retain(core, bitmap)?;
    Bitmap::release(core, display.destination)?;
    display.destination = bitmap;
    write_generic(core, this, display)?;
    Ok(SUCCESS)
}

async fn get_destination(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDISPLAY_GetDestination({this:#x})");
    let display: Display = read_generic(core, this)?;
    Bitmap::retain(core, display.destination)?;
    Ok(display.destination)
}

async fn get_device_bitmap(core: &mut ArmCore, _: &mut Context, this: u32, out: u32) -> Result<u32> {
    tracing::debug!("IDISPLAY_GetDeviceBitmap({this:#x}, {out:#x})");
    let display: Display = read_generic(core, this)?;
    Bitmap::retain(core, display.device_bitmap)?;
    write_generic(core, out, display.device_bitmap)?;
    Ok(SUCCESS)
}

stub!(set_font, "IDISPLAY_SetFont", (this, font, new_font), 0);
stub!(set_clip_rect, "IDISPLAY_SetClipRect", (this, rect));
stub!(get_clip_rect, "IDISPLAY_GetClipRect", (this, rect));
stub!(clone, "IDISPLAY_Clone", (this, out), EUNSUPPORTED);
stub!(make_default, "IDISPLAY_MakeDefault", (this));
stub!(is_enabled, "IDISPLAY_IsEnabled", (this), 1);
stub!(notify_enable, "IDISPLAY_NotifyEnable", (this, callback), EUNSUPPORTED);

pub fn control_text(core: &mut ArmCore, system: &System, address: u32, rect: [i16; 4], text: &str) -> Result<()> {
    let display: Display = read_generic(core, address)?;
    let mut canvas = display.canvas(core)?;
    let [x, y, width, height] = rect;
    let clip = Clip {
        x: x.into(),
        y: y.into(),
        width: width.max(0) as u32,
        height: height.max(0) as u32,
    };
    paint_rect(
        &mut canvas,
        clip,
        display.color(RGB_NONE, CLR_FRAME),
        display.color(RGB_NONE, CLR_BACKGROUND),
        RECT_FRAME | RECT_FILL,
    );
    canvas.draw_text(
        system.platform().font(),
        text,
        clip.x + 1,
        clip.y + 1,
        TextAlignment::Left,
        display.color(RGB_NONE, CLR_TEXT),
        clip,
    );
    display.write_image(core, canvas.image())?;
    system.platform().screen().paint(canvas.image());
    Ok(())
}

#[cfg(test)]
mod tests {
    use core::mem::size_of;

    use bytemuck::Zeroable;

    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{ByteWrite, Result, read_generic};

    use crate::{allocate, bitmap::Dib, shell::Shell};

    use super::{AEECLSID_WINBMP, DeviceBitmap, convert_bmp};

    #[test]
    fn converted_bitmap_describes_its_pixels() -> Result<()> {
        // 1x2, 24 bits per pixel, bottom row first: blue below red.
        const BMP: &[u8] = b"BM\x3e\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x01\0\0\0\x02\0\0\0\x01\0\x18\0\
            \0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\xff\0\0\0\0\0\xff\0";

        let mut core = ArmCore::new(wie_backend::Options::default())?;
        Allocator::init(&mut core)?;
        let shell = allocate(&mut core, Shell::zeroed())?;
        let source = Allocator::alloc(&mut core, BMP.len() as u32)?;
        core.write_bytes(source, BMP)?;

        let bitmap = convert_bmp(&mut core, shell, AEECLSID_WINBMP, source, 0, 0)?;
        let dib: Dib = read_generic(&core, bitmap)?;
        assert_eq!(dib.pixels, bitmap + size_of::<DeviceBitmap>() as u32);
        assert_eq!((dib.width, dib.height, dib.pitch), (1, 2, 4));
        assert_eq!(read_generic::<[u16; 3], _>(&core, dib.pixels)?, [0xf800, 0, 0x001f]);
        Ok(())
    }
}
