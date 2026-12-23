use alloc::{boxed::Box, vec, vec::Vec};

use wie_backend::canvas::{ArgbPixel, Image, PixelType, Rgb565Pixel, VecImageBuffer, decode_image};
use wie_util::{Result, WieError};

use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr, WIPICWord};

use crate::{api::graphics::framebuffer::FrameBuffer, context::WIPICContext};

pub fn decode_image_planes(
    context: &mut dyn WIPICContext,
    buf: WIPICIndirectPtr,
    offset: WIPICWord,
    len: WIPICWord,
) -> Result<(WIPICFramebuffer, WIPICFramebuffer)> {
    let address = context.data_ptr(buf)?.checked_add(offset).ok_or(WieError::AllocationFailure)?;
    let mut data = vec![0; len as usize];
    context.read_bytes(address, &mut data)?;
    let image = decode_image(&data)?;
    let colors = image.colors();
    // Native callers read image pixels in the display's RGB565 format.
    let pixels = VecImageBuffer::<Rgb565Pixel>::from_raw(
        image.width(),
        image.height(),
        colors.iter().copied().map(Rgb565Pixel::from_color).collect(),
    );
    let img_framebuffer = FrameBuffer::from_image(context, &pixels)?;
    let mask_framebuffer = if colors.iter().any(|color| color.a != 255) {
        let mask = FrameBuffer::new(context, image.width(), image.height(), 8)?;
        mask.write(context, &colors.iter().map(|color| color.a).collect::<Vec<_>>())?;
        mask
    } else {
        FrameBuffer::empty()
    };

    Ok((img_framebuffer.0, mask_framebuffer.0))
}

/// Frees the encoded data of a created image, which the platform takes over. Apps also pack several
/// images into one buffer, create each by offset and free the buffer themselves, so a buffer that
/// holds more than this image is left to the app.
pub fn release_image_data(context: &mut dyn WIPICContext, buf: WIPICIndirectPtr, offset: WIPICWord, len: WIPICWord) -> Result<()> {
    let Some(allocation) = context.live_allocation(buf)? else {
        return Ok(());
    };
    if offset != 0 || context.data_ptr(buf)? + len < allocation.address + allocation.size {
        return Ok(());
    }

    context.free_raw(allocation.address, allocation.size)
}

pub fn image_buffer(context: &mut dyn WIPICContext, img: WIPICFramebuffer, mask: WIPICFramebuffer) -> Result<Box<dyn Image>> {
    let pixels = FrameBuffer(img).image(context)?;
    if mask.buf.0 == 0 {
        return Ok(pixels);
    }

    let mut alpha = vec![0; (mask.bpl * mask.height) as usize];
    context.read_bytes(context.data_ptr(mask.buf)?, &mut alpha)?;
    let colors = pixels
        .colors()
        .into_iter()
        .zip(alpha)
        .map(|(mut color, alpha)| {
            color.a = alpha;
            ArgbPixel::from_color(color)
        })
        .collect();
    Ok(Box::new(VecImageBuffer::<ArgbPixel>::from_raw(img.width, img.height, colors)))
}
