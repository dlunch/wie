use alloc::vec::Vec;
use core::mem::size_of;

use bytemuck::{Pod, Zeroable, cast_slice};

use wie_backend::canvas::{ArgbPixel, Canvas, PixelType, VecImageBuffer, decode_image};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteWrite, Result, read_generic, write_generic};

use crate::{
    Context, Method, Object,
    display::{AEE_RO_COPY, Display, blit, read_bitmap_data, record_size},
};

const IPARM_SIZE: u32 = 0;
const IPARM_OFFSET: u32 = 1;
const IPARM_CXFRAME: u32 = 2;
const IPARM_ROP: u32 = 3;
const IPARM_NFRAMES: u32 = 4;
const IPARM_OFFSCREEN: u32 = 6;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct ResourceImage {
    object: Object,
    display: u32,
    width: u32,
    height: u32,
    draw_width: u32,
    draw_height: u32,
    x: i32,
    y: i32,
    operation: u32,
    offscreen: u32,
}

pub fn new(core: &mut ArmCore, vtable: u32, display: u32, mime: &str, body: &[u8]) -> Result<u32> {
    if !mime.starts_with("image/") {
        return Ok(0);
    }
    let Ok(image) = decode_image(body) else { return Ok(0) };
    let width = image.width();
    let height = image.height();
    let size = size_of::<ResourceImage>() as u32;
    let address = Allocator::alloc(core, record_size::<ResourceImage, u32>(width, height)?)?;
    let resource = ResourceImage {
        object: Object { vt: vtable, refs: 1 },
        display,
        width,
        height,
        draw_width: width,
        draw_height: height,
        x: 0,
        y: 0,
        operation: AEE_RO_COPY,
        offscreen: 0,
    };
    write_generic(core, address, resource)?;
    let pixels: Vec<u32> = image.colors().into_iter().map(ArgbPixel::from_color).collect();
    core.write_bytes(address + size, cast_slice(&pixels))?;
    Object::retain(core, display)?;
    Ok(address)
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
        let image: ResourceImage = read_generic(core, this)?;
        Display::release(core, image.display)?;
        Allocator::free(core, this, record_size::<ResourceImage, u32>(image.width, image.height)?)?;
    }
    Ok(refs)
}

async fn draw(core: &mut ArmCore, ctx: &mut Context, this: u32, x: u32, y: u32) -> Result<()> {
    tracing::debug!("IIMAGE_Draw({this:#x}, {x:#x}, {y:#x})");
    let image: ResourceImage = read_generic(core, this)?;
    let display: Display = read_generic(core, image.display)?;
    let mut canvas = display.canvas(core)?;
    let raw = read_bitmap_data(core, this + size_of::<ResourceImage>() as u32, image.width, image.height)?;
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
stub!(get_info, "IIMAGE_GetInfo", (this, info));

async fn set_parm(core: &mut ArmCore, _: &mut Context, this: u32, parm: u32, p1: u32, p2: u32) -> Result<()> {
    tracing::debug!("IIMAGE_SetParm({this:#x}, {parm:#x}, {p1:#x}, {p2:#x})");
    let mut image: ResourceImage = read_generic(core, this)?;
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
stub!(set_stream, "IIMAGE_SetStream", (this, stream));
stub!(handle_event, "IIMAGE_HandleEvent", (this, event, key, data), 0);
stub!(notify, "IIMAGE_Notify", (this, callback, user));
