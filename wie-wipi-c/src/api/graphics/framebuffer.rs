use alloc::{boxed::Box, collections::BTreeSet, vec, vec::Vec};
use core::ops::{Deref, DerefMut};

use bytemuck::{Pod, cast_slice_mut};

use wipi_types::{
    ktf::wipic::WIPICGraphicsContext,
    wipic::{WIPICFramebuffer, WIPICIndirectPtr, WIPICWord},
};

use wie_backend::canvas::{
    ArgbPixel, Canvas, Clip, Color, Image, ImageBufferCanvas, PixelType, Rasterizer, Rgb8Pixel, Rgb565Pixel, VecImageBuffer, clip_blit,
};
use wie_util::{Result, WieError, read_generic, write_generic};

use crate::context::WIPICContext;

// same 256MB as wie_core_arm's HEAP_SIZE; not referenced directly to avoid the dependency
const MAX_FRAMEBUFFER_BYTES: u32 = 0x1000_0000;

fn buffer_size(width: u32, height: u32, bytes_per_pixel: u32) -> Result<(u32, u32)> {
    let bpl = width.checked_mul(bytes_per_pixel).ok_or(WieError::AllocationFailure)?;
    let size = bpl.checked_mul(height).ok_or(WieError::AllocationFailure)?;
    if size > MAX_FRAMEBUFFER_BYTES {
        return Err(WieError::AllocationFailure);
    }

    Ok((size, bpl))
}

pub enum PixelOrder {
    SourceFirst,
    DestinationFirst,
}

pub enum PixelOperation {
    Alpha(u8),
    Xor,
    Guest { address: u32, param: u32, order: PixelOrder },
}

impl From<&WIPICGraphicsContext> for PixelOperation {
    fn from(gc: &WIPICGraphicsContext) -> Self {
        if gc.pixel_op_func_ptr != 0 {
            Self::Guest {
                address: gc.pixel_op_func_ptr,
                param: gc.param1,
                order: PixelOrder::SourceFirst,
            }
        } else if gc.mask & super::CONTEXT_XOR_MASK != 0 {
            Self::Xor
        } else if gc.mask & super::CONTEXT_ALPHA_MASK != 0 {
            Self::Alpha(gc.alpha as u8)
        } else {
            Self::Alpha(255)
        }
    }
}

pub struct FrameBuffer(pub WIPICFramebuffer);

impl FrameBuffer {
    pub fn into_handle(self, context: &mut dyn WIPICContext) -> Result<WIPICIndirectPtr> {
        let handle = context.alloc(size_of::<WIPICFramebuffer>() as WIPICWord)?;
        write_generic(context, context.data_ptr(handle)?, self.0)?;
        Ok(handle)
    }

    pub fn empty() -> Self {
        Self(WIPICFramebuffer {
            width: 0,
            height: 0,
            bpl: 0,
            bpp: 0,
            buf: WIPICIndirectPtr(0),
        })
    }

    pub fn new(context: &mut dyn WIPICContext, width: WIPICWord, height: WIPICWord, bpp: WIPICWord) -> Result<Self> {
        let bytes_per_pixel = bpp / 8;

        let (size, bpl) = buffer_size(width, height, bytes_per_pixel)?;
        let buf = context.alloc(size)?;
        // The heap hands back whatever a freed block held, so a new surface starts black rather than
        // showing it until the app first draws over the whole surface.
        context.write_bytes(context.data_ptr(buf)?, &vec![0; size as usize])?;

        Ok(Self(WIPICFramebuffer {
            width,
            height,
            bpl,
            bpp: bytes_per_pixel * 8,
            buf,
        }))
    }

    pub fn from_image(context: &mut dyn WIPICContext, image: &dyn Image) -> Result<Self> {
        let (size, bpl) = buffer_size(image.width(), image.height(), image.bytes_per_pixel())?;
        let buf = context.alloc(size)?;

        context.write_bytes(context.data_ptr(buf)?, &image.raw())?;

        Ok(Self(WIPICFramebuffer {
            width: image.width(),
            height: image.height(),
            bpl,
            bpp: image.bytes_per_pixel() * 8,
            buf,
        }))
    }

    fn data<T: Pod>(&self, context: &dyn WIPICContext) -> Result<Vec<T>> {
        let (size, _) = buffer_size(self.0.width, self.0.height, self.0.bpp / 8)?;
        let mut buf = vec![T::zeroed(); size as usize / size_of::<T>()];
        context.read_bytes(context.data_ptr(self.0.buf)?, cast_slice_mut(&mut buf))?;

        Ok(buf)
    }

    pub fn image(&self, context: &mut dyn WIPICContext) -> Result<Box<dyn Image>> {
        Ok(match self.0.bpp {
            16 => Box::new(VecImageBuffer::<Rgb565Pixel>::from_raw(
                self.0.width as _,
                self.0.height as _,
                self.data(context)?,
            )),
            32 => Box::new(VecImageBuffer::<ArgbPixel>::from_raw(
                self.0.width as _,
                self.0.height as _,
                self.data(context)?,
            )),
            _ => unimplemented!("Unsupported pixel format: {}", self.0.bpp),
        })
    }

    pub fn canvas<'a>(&'a self, context: &'a mut dyn WIPICContext) -> Result<FramebufferCanvas<'a>> {
        let canvas: Box<dyn Canvas> = match self.0.bpp {
            16 => Box::new(ImageBufferCanvas::new(VecImageBuffer::<Rgb565Pixel>::from_raw(
                self.0.width as _,
                self.0.height as _,
                self.data(context)?,
            ))),
            32 => Box::new(ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::from_raw(
                self.0.width as _,
                self.0.height as _,
                self.data(context)?,
            ))),
            _ => unimplemented!("Unsupported pixel format: {}", self.0.bpp),
        };

        Ok(FramebufferCanvas {
            framebuffer: self,
            context,
            canvas,
            flushed: false,
        })
    }

    pub async fn draw(
        &self,
        context: &mut dyn WIPICContext,
        operation: impl Into<PixelOperation>,
        draw: impl FnOnce(&mut dyn Rasterizer),
    ) -> Result<()> {
        let operation = operation.into();
        if matches!(operation, PixelOperation::Alpha(255)) {
            let mut canvas = self.canvas(context)?;
            draw(&mut *canvas.canvas);
            return canvas.flush();
        }
        if self.0.bpp != 16 {
            return Err(WieError::FatalError(alloc::format!(
                "Pixel operation on unsupported {} bpp framebuffer",
                self.0.bpp
            )));
        }
        let mut writes = PixelWrites {
            width: self.0.width,
            height: self.0.height,
            pixels: Vec::new(),
        };
        draw(&mut writes);
        let base = context.data_ptr(self.0.buf)?;
        for (x, y, color) in writes.pixels {
            // A guest call can yield or inspect any pixel committed by an earlier call.
            let offset = u64::from(y as u32) * u64::from(self.0.bpl) + u64::from(x as u32) * size_of::<u16>() as u64;
            let address = u32::try_from(u64::from(base) + offset).map_err(|_| WieError::InvalidMemoryAccess(base))?;
            let dst: u16 = read_generic(context, address)?;
            let src = Rgb565Pixel::from_color(color);
            let result = match operation {
                PixelOperation::Guest { address, param, ref order } => {
                    let (first, second) = match order {
                        PixelOrder::SourceFirst => (src, dst),
                        PixelOrder::DestinationFirst => (dst, src),
                    };
                    context.call_function(address, &[u32::from(first), u32::from(second), param]).await? as u16
                }
                PixelOperation::Xor => src ^ dst,
                PixelOperation::Alpha(alpha) => blend_rgb565(src, dst, alpha),
            };
            let result = if color.a == 255 { result } else { blend_rgb565(result, dst, color.a) };
            write_generic(context, address, result)?;
        }
        Ok(())
    }

    pub async fn copy_from(
        &self,
        context: &mut dyn WIPICContext,
        source: &Self,
        (dx, dy): (i32, i32),
        Clip { x: sx, y: sy, width, height }: Clip,
        clip: Clip,
        graphics: &WIPICGraphicsContext,
    ) -> Result<()> {
        if self.0.bpp != 16 || source.0.bpp != 16 || !matches!(PixelOperation::from(graphics), PixelOperation::Alpha(255)) {
            let image = source.image(context)?;
            return self
                .draw(context, graphics, move |canvas| canvas.draw(dx, dy, width, height, &*image, sx, sy, clip))
                .await;
        }

        let Some((dst, src)) = clip_blit(
            (dx, dy),
            (sx, sy),
            (width, height),
            (self.0.width, self.0.height),
            (source.0.width, source.0.height),
            clip,
        ) else {
            return Ok(());
        };
        let pixel_bytes = size_of::<u16>() as u32;
        let (size, row_bytes) = buffer_size(src.width, src.height, pixel_bytes)?;
        let src_base = context.data_ptr(source.0.buf)?;
        let dst_base = context.data_ptr(self.0.buf)?;
        let row_address = |base, stride, region: Clip, row| {
            let offset = (region.y as u64 + row as u64) * u64::from(stride) + region.x as u64 * u64::from(pixel_bytes);
            u32::try_from(u64::from(base) + offset).map_err(|_| WieError::InvalidMemoryAccess(base))
        };

        // Snapshot the visible source before writing because guest framebuffer views may alias.
        let mut pixels = vec![0; size as usize];
        for (row, data) in pixels.chunks_exact_mut(row_bytes as usize).enumerate() {
            context.read_bytes(row_address(src_base, source.0.bpl, src, row)?, data)?;
        }
        for (row, data) in pixels.chunks_exact(row_bytes as usize).enumerate() {
            context.write_bytes(row_address(dst_base, self.0.bpl, dst, row)?, data)?;
        }
        Ok(())
    }

    pub fn write(&self, context: &mut dyn WIPICContext, data: &[u8]) -> Result<()> {
        context.write_bytes(context.data_ptr(self.0.buf)?, data)
    }

    pub fn pixel_to_color(&self, pixel: WIPICWord) -> Color {
        match self.0.bpp {
            16 => Rgb565Pixel::to_color(pixel as u16),
            _ => Rgb8Pixel::to_color(pixel),
        }
    }
}

fn blend_rgb565(src: u16, dst: u16, alpha: u8) -> u16 {
    let a = u16::from(alpha);
    let blend = |shift: u32, mask: u16| (((src >> shift) & mask) * a + ((dst >> shift) & mask) * (255 - a)) / 255;
    (blend(11, 31) << 11) | (blend(5, 63) << 5) | blend(0, 31)
}

struct PixelWrites {
    width: u32,
    height: u32,
    pixels: Vec<(i32, i32, Color)>,
}

impl Rasterizer for PixelWrites {
    fn width(&self) -> u32 {
        self.width
    }
    fn height(&self) -> u32 {
        self.height
    }

    fn write_sample(&mut self, x: i32, y: i32, mut color: Color, blend: bool) {
        if blend && color.a == 0 {
            return;
        }
        if !blend {
            color.a = 255;
        }
        if x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height {
            self.pixels.push((x, y, color));
        }
    }

    fn draw_arc(&mut self, x: i32, y: i32, w: u32, h: u32, start: i32, sweep: i32, color: Color, clip: Clip) {
        // Rounded samples can hit the same pixel several times along one stroke.
        wie_backend::canvas::draw_arc(self, x, y, w, h, start, sweep, color, clip);
        let mut visited = BTreeSet::new();
        self.pixels.retain(|&(x, y, _)| visited.insert((x, y)));
    }
}

pub struct FramebufferCanvas<'a> {
    framebuffer: &'a FrameBuffer,
    context: &'a mut dyn WIPICContext,
    canvas: Box<dyn Canvas>,
    flushed: bool,
}

impl FramebufferCanvas<'_> {
    pub fn flush(mut self) -> Result<()> {
        self.flushed = true;

        self.framebuffer.write(self.context, &self.canvas.image().raw())
    }
}

// best-effort fallback for canvases dropped without an explicit flush
impl Drop for FramebufferCanvas<'_> {
    fn drop(&mut self) {
        if self.flushed {
            return;
        }

        tracing::warn!("framebuffer canvas dropped without explicit flush; write-back errors will be lost");

        if let Err(err) = self.framebuffer.write(self.context, &self.canvas.image().raw()) {
            tracing::error!("Failed to flush framebuffer canvas: {err}");
        }
    }
}

impl Deref for FramebufferCanvas<'_> {
    type Target = dyn Canvas;

    fn deref(&self) -> &Self::Target {
        &*self.canvas
    }
}

impl DerefMut for FramebufferCanvas<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut *self.canvas
    }
}
