use alloc::vec::Vec;
use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable, cast_slice};

use wie_backend::canvas::{ArgbPixel, Canvas, Image, PixelType, VecImageBuffer, decode_image};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, ByteWrite, Result, read_generic, write_generic};

use crate::{
    Context, Method, Object, StreamVtable, allocate,
    display::{AEE_RO_COPY, Display, blit, read_bitmap_data, record_size},
    invoke,
    sdk::ImageInfo,
};

const IPARM_SIZE: u32 = 0;
const IPARM_OFFSET: u32 = 1;
const IPARM_CXFRAME: u32 = 2;
const IPARM_ROP: u32 = 3;
const IPARM_NFRAMES: u32 = 4;
const IPARM_OFFSCREEN: u32 = 6;
const STREAM_BUFFER_SIZE: u32 = 4096;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct ImageObject {
    object: Object,
    display: u32,
    pixels: u32,
    width: u32,
    height: u32,
    draw_width: u32,
    draw_height: u32,
    x: i32,
    y: i32,
    operation: u32,
    offscreen: u32,
}

pub fn new(core: &mut ArmCore, vtable: u32, display: u32) -> Result<u32> {
    Object::retain(core, display)?;
    allocate(
        core,
        ImageObject {
            object: Object { vt: vtable, refs: 1 },
            display,
            operation: AEE_RO_COPY,
            ..ImageObject::zeroed()
        },
    )
}

pub fn from_resource(core: &mut ArmCore, vtable: u32, display: u32, mime: &str, body: &[u8]) -> Result<u32> {
    if !mime.starts_with("image/") {
        return Ok(0);
    }
    let Ok(image) = decode_image(body) else { return Ok(0) };
    let address = new(core, vtable, display)?;
    set_image(core, address, image.as_ref())?;
    Ok(address)
}

fn set_image(core: &mut ArmCore, this: u32, source: &dyn Image) -> Result<()> {
    let mut image: ImageObject = read_generic(core, this)?;
    image.free_pixels(core)?;
    image.width = source.width();
    image.height = source.height();
    image.draw_width = image.width;
    image.draw_height = image.height;
    image.pixels = Allocator::alloc(core, record_size::<(), u32>(image.width, image.height)?)?;
    let pixels: Vec<u32> = source.colors().into_iter().map(ArgbPixel::from_color).collect();
    core.write_bytes(image.pixels, cast_slice(&pixels))?;
    write_generic(core, this, image)
}

impl ImageObject {
    fn free_pixels(&self, core: &mut ArmCore) -> Result<()> {
        if self.pixels == 0 {
            return Ok(());
        }
        Allocator::free(core, self.pixels, record_size::<(), u32>(self.width, self.height)?)
    }
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    draw,
    draw_frame,
    get_info,
    set_parm,
    start,
    stop,
    set_stream,
    handle_event,
    notify
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IIMAGE_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IIMAGE_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        let image: ImageObject = read_generic(core, this)?;
        Display::release(core, image.display)?;
        image.free_pixels(core)?;
        Allocator::free(core, this, size_of::<ImageObject>() as u32)?;
    }
    Ok(refs)
}

async fn draw(core: &mut ArmCore, ctx: &mut Context, this: u32, x: u32, y: u32) -> Result<()> {
    tracing::debug!("IIMAGE_Draw({this:#x}, {x:#x}, {y:#x})");
    let image: ImageObject = read_generic(core, this)?;
    let display: Display = read_generic(core, image.display)?;
    let mut canvas = display.canvas(core)?;
    let raw = read_bitmap_data(core, image.pixels, image.width, image.height)?;
    let source = VecImageBuffer::<ArgbPixel>::from_raw(image.width, image.height, raw);
    blit(
        &mut canvas,
        &source,
        (x as i32, y as i32),
        (image.x, image.y),
        (image.draw_width, image.draw_height),
        image.operation,
    );
    display.write_image(core, canvas.image())?;
    // Only the device bitmap is presented; an offscreen destination reaches the screen through a blit.
    if image.offscreen == 0 && display.destination == display.device_bitmap {
        ctx.system.platform().screen().paint(canvas.image());
    }
    Ok(())
}

stub!(draw_frame, "IIMAGE_DrawFrame", (this, frame, x, y));

async fn get_info(core: &mut ArmCore, _: &mut Context, this: u32, info: u32) -> Result<()> {
    tracing::debug!("IIMAGE_GetInfo({this:#x}, {info:#x})");
    let image: ImageObject = read_generic(core, this)?;
    write_generic(
        core,
        info,
        ImageInfo {
            width: image.width as u16,
            height: image.height as u16,
            frame_width: image.draw_width as u16,
            ..ImageInfo::zeroed()
        },
    )
}

async fn set_parm(core: &mut ArmCore, _: &mut Context, this: u32, parm: u32, p1: u32, p2: u32) -> Result<()> {
    tracing::debug!("IIMAGE_SetParm({this:#x}, {parm:#x}, {p1:#x}, {p2:#x})");
    let mut image: ImageObject = read_generic(core, this)?;
    match parm {
        IPARM_SIZE => {
            image.draw_width = p1;
            image.draw_height = p2;
        }
        IPARM_OFFSET => {
            image.x = p1 as i32;
            image.y = p2 as i32;
        }
        IPARM_CXFRAME => image.draw_width = p1,
        IPARM_ROP => image.operation = p1,
        IPARM_NFRAMES => image.draw_width = if p1 as i32 > 0 { image.width / p1 } else { image.height },
        IPARM_OFFSCREEN => image.offscreen = p1,
        _ => {
            tracing::warn!("stub IIMAGE_SetParm({this:#x}, {parm:#x}, {p1:#x}, {p2:#x})");
            return Ok(());
        }
    }
    write_generic(core, this, image)
}

stub!(start, "IIMAGE_Start", (this, x, y));
stub!(stop, "IIMAGE_Stop", (this));

async fn set_stream(core: &mut ArmCore, _: &mut Context, this: u32, stream: u32) -> Result<()> {
    tracing::debug!("IIMAGE_SetStream({this:#x}, {stream:#x})");
    let buffer = Allocator::alloc(core, STREAM_BUFFER_SIZE)?;
    let mut data = Vec::new();
    loop {
        let args = [stream, buffer, STREAM_BUFFER_SIZE];
        let count = invoke(core, "IASTREAM_Read", offset_of!(StreamVtable, read), &args).await? as i32;
        if count <= 0 {
            break;
        }
        let start = data.len();
        data.resize(start + count as usize, 0);
        core.read_bytes(buffer, &mut data[start..])?;
    }
    Allocator::free(core, buffer, STREAM_BUFFER_SIZE)?;
    match decode_image(&data) {
        Ok(image) => set_image(core, this, image.as_ref()),
        Err(err) => {
            tracing::warn!("Cannot decode the image of stream {stream:#x}: {err}");
            Ok(())
        }
    }
}

stub!(handle_event, "IIMAGE_HandleEvent", (this, event, key, data), 0);
stub!(notify, "IIMAGE_Notify", (this, callback, user));
