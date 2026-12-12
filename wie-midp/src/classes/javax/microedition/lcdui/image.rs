use alloc::{borrow::Cow, boxed::Box, format, vec, vec::Vec};
use core::marker::PhantomData;

use bytemuck::{Zeroable, cast_slice, cast_vec};
use jvm::{
    Array, ClassInstanceRef, Jvm, Result as JvmResult,
    runtime::{JavaIoInputStream, JavaLangClass, JavaLangString},
};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{
    io::InputStream,
    lang::{Class, String},
};

use wie_backend::canvas::{
    ArgbPixel, Canvas, Color, Image as BackendImage, ImageBuffer, ImageBufferCanvas, PixelType, Rgb332Pixel, Rgb565Pixel, decode_image,
};
use wie_jvm_support::{JvmSupport, WieJvmContext};

use crate::classes::javax::microedition::lcdui::Graphics;

pub struct PixelBuffer {
    pub pixels: ClassInstanceRef<Array<i8>>,
    pub width: i32,
    pub height: i32,
    pub stride: i32,
}

// class javax.microedition.lcdui.Image
#[java_class(name = "javax/microedition/lcdui/Image", public)]
pub struct Image {
    #[field(private, static)]
    graphicsClass: ClassInstanceRef<Class>,
    #[field(private)]
    w: i32,
    #[field(private)]
    h: i32,
    #[field(private)]
    imgData: ClassInstanceRef<Array<i8>>,
    #[field(private)]
    bpl: i32,
    #[field(private)]
    mutable: bool,
}

#[java_methods]
impl Image {
    // SKVM exposes a public no-argument constructor.
    #[method(constructor, public)]
    async fn init_empty(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Image::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(constructor)]
    async fn init(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        width: i32,
        height: i32,
        img_data: ClassInstanceRef<Array<i8>>,
        bpl: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Image::<init>({this:?}, {width}, {height}, {img_data:?}, {bpl})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        jvm.put_field(&this, "javax/microedition/lcdui/Image", "w", "I", width).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Image", "h", "I", height).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Image", "imgData", "[B", img_data).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Image", "bpl", "I", bpl).await?;

        Ok(())
    }

    #[method(public, static)]
    async fn create_image(jvm: &Jvm, _: &mut WieJvmContext, width: i32, height: i32) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("javax.microedition.lcdui.Image::createImage({width}, {height})");

        if width <= 0 || height <= 0 {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "image dimensions must be positive")
                .await);
        }

        let bytes_per_pixel = 4;

        let image = Self::create_image_instance(
            jvm,
            width as _,
            height as _,
            &vec![255; (width * height * bytes_per_pixel) as usize],
            bytes_per_pixel as _,
        )
        .await?;
        jvm.put_field(&image, "javax/microedition/lcdui/Image", "mutable", "Z", true).await?;

        Ok(image)
    }

    #[method(name = "createRGBImage", public, static)]
    async fn create_rgb_image(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        rgb: ClassInstanceRef<Array<i32>>,
        width: i32,
        height: i32,
        process_alpha: bool,
    ) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("javax.microedition.lcdui.Image::createRGBImage({rgb:?}, {width}, {height}, {process_alpha})");

        if rgb.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "rgb is null").await);
        }
        if width <= 0 || height <= 0 {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "image dimensions must be positive")
                .await);
        }
        let count = i64::from(width) * i64::from(height);
        if count > jvm.array_length(&rgb).await? as i64 {
            return Err(jvm.exception("java/lang/ArrayIndexOutOfBoundsException", "rgb is too small").await);
        }

        let mut pixels: Vec<i32> = jvm.load_array(&rgb, 0, count as usize).await?;
        if !process_alpha {
            for pixel in &mut pixels {
                *pixel |= 0xff000000u32 as i32;
            }
        }
        Self::create_image_instance(jvm, width as _, height as _, cast_slice(&pixels), 4).await
    }

    #[method(name = "createImage", public, static)]
    async fn create_image_from_name(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("javax.microedition.lcdui.Image::createImage({name:?})");

        let name = JavaLangString::to_rust_string(jvm, &name).await?;

        let Some(stream) = JvmSupport::open_resource(jvm, &name).await? else {
            let exception = jvm
                .exception("java/io/FileNotFoundException", &format!("Resource not found: {name}"))
                .await;
            return Err(exception);
        };

        // The stream overload reports undecodable data as an IOException, which this overload requires as well.
        jvm.invoke_static(
            "javax/microedition/lcdui/Image",
            "createImage",
            "(Ljava/io/InputStream;)Ljavax/microedition/lcdui/Image;",
            (stream,),
        )
        .await
    }

    #[method(name = "createImage", public, static)]
    async fn create_image_from_data(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        data: ClassInstanceRef<Array<i8>>,
        image_offset: i32,
        image_length: i32,
    ) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("javax.microedition.lcdui.Image::createImage({data:?}, {image_offset}, {image_length})");

        let mut image_data = vec![0; image_length as usize];
        data.as_array_instance().unwrap().read(image_offset as _, &mut image_data)?;

        let image = {
            let result = decode_image(&cast_vec(image_data));
            if let Ok(image) = result {
                image
            } else {
                tracing::error!("Failed to decode image: {:?}", result.err());
                let exception = jvm.exception("java/lang/IllegalArgumentException", "Failed to decode image").await;

                return Err(exception);
            }
        };

        Self::create_image_instance(jvm, image.width(), image.height(), &image.raw(), image.bytes_per_pixel()).await
    }

    #[method(name = "createImage", public, static)]
    async fn create_image_from_image(jvm: &Jvm, _: &mut WieJvmContext, image: ClassInstanceRef<Image>) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("javax.microedition.lcdui.Image::createImage({image:?})");

        let src_image = Image::image(jvm, &image).await?;

        Self::create_image_instance(jvm, src_image.width(), src_image.height(), &src_image.raw(), src_image.bytes_per_pixel()).await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(name = "createImage", public, static)]
    async fn create_image_from_region(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        image: ClassInstanceRef<Image>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        transform: i32,
    ) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("javax.microedition.lcdui.Image::createImage({image:?}, {x}, {y}, {width}, {height}, {transform})");

        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image is null").await);
        }

        let src_image = Image::image(jvm, &image).await?;
        let region = if width > 0 && height > 0 {
            Self::transform_region(&*src_image, x, y, width, height, transform)
        } else {
            None
        };
        let Some((width, height, pixels)) = region else {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "Invalid image region or transform")
                .await);
        };

        Self::create_image_instance(jvm, width as _, height as _, cast_slice(&pixels), 4).await
    }

    // Copies a source region as ARGB pixels with a Sprite transform applied, returning the resulting size.
    // Returns None when the transform is unknown or the region leaves the source bounds.
    pub fn transform_region(src: &dyn BackendImage, x: i32, y: i32, width: i32, height: i32, transform: i32) -> Option<(i32, i32, Vec<u32>)> {
        let in_bounds = x >= 0
            && y >= 0
            && width >= 0
            && height >= 0
            && x as i64 + width as i64 <= src.width() as i64
            && y as i64 + height as i64 <= src.height() as i64;
        if !in_bounds || !(0..8).contains(&transform) {
            return None;
        }

        // Transforms 4 to 7 include a quarter turn, which swaps the output dimensions.
        let (out_width, out_height) = if transform >= 4 { (height, width) } else { (width, height) };
        if width == 0 || height == 0 {
            return Some((out_width, out_height, Vec::new()));
        }
        let inverse = match transform {
            5 => 6,
            6 => 5,
            other => other,
        };
        let mut pixels = vec![0; out_width as usize * out_height as usize];
        for src_y in 0..height {
            let row = src.get_pixels(x, y + src_y, width as u32);
            for (src_x, color) in row.into_iter().enumerate() {
                let (out_x, out_y) = Self::transform_source(inverse, out_width, out_height, src_x as i32, src_y);
                pixels[out_y as usize * out_width as usize + out_x as usize] = ArgbPixel::from_color(color);
            }
        }

        Some((out_width, out_height, pixels))
    }

    // Maps a pixel of a transformed region back to its position in the untransformed width x height region.
    pub fn transform_source(transform: i32, width: i32, height: i32, out_x: i32, out_y: i32) -> (i32, i32) {
        match transform {
            1 => (out_x, height - 1 - out_y),             // TRANS_MIRROR_ROT180
            2 => (width - 1 - out_x, out_y),              // TRANS_MIRROR
            3 => (width - 1 - out_x, height - 1 - out_y), // TRANS_ROT180
            4 => (out_y, out_x),                          // TRANS_MIRROR_ROT270
            5 => (out_y, height - 1 - out_x),             // TRANS_ROT90
            6 => (width - 1 - out_y, out_x),              // TRANS_ROT270
            7 => (width - 1 - out_y, height - 1 - out_x), // TRANS_MIRROR_ROT90
            _ => (out_x, out_y),                          // TRANS_NONE
        }
    }

    #[method(name = "createImage", public, static)]
    async fn create_image_from_stream(jvm: &Jvm, _: &mut WieJvmContext, stream: ClassInstanceRef<InputStream>) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("javax.microedition.lcdui.Image::createImage({stream:?})");

        if stream.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "stream is null").await);
        }

        let image_data = JavaIoInputStream::read_until_end(jvm, &stream).await?;
        // Unlike the byte array overload, a stream that cannot be decoded is an I/O failure.
        let Ok(image) = decode_image(&image_data) else {
            return Err(jvm.exception("java/io/IOException", "Failed to decode image").await);
        };

        Self::create_image_instance(jvm, image.width(), image.height(), &image.raw(), image.bytes_per_pixel()).await
    }

    #[method(public)]
    async fn get_graphics(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Graphics>> {
        tracing::debug!("javax.microedition.lcdui.Image::getGraphics({this:?})");

        let mutable: bool = jvm.get_field(&this, "javax/microedition/lcdui/Image", "mutable", "Z").await?;
        if !mutable {
            return Err(jvm.exception("java/lang/IllegalStateException", "image is immutable").await);
        }

        let class: ClassInstanceRef<Class> = jvm
            .get_static_field("javax/microedition/lcdui/Image", "graphicsClass", "Ljava/lang/Class;")
            .await?;
        let name = if class.is_null() {
            Cow::Borrowed("javax/microedition/lcdui/Graphics")
        } else {
            Cow::Owned(JavaLangClass::name(jvm, &class).await?)
        };
        let instance = jvm.new_class(&name, "(Ljavax/microedition/lcdui/Image;)V", (this,)).await?;

        Ok(instance.into())
    }

    #[method(public)]
    async fn get_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Image::getWidth({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/Image", "w", "I").await
    }

    #[method(public)]
    async fn get_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Image::getHeight({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/Image", "h", "I").await
    }

    #[method(public)]
    async fn is_mutable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.lcdui.Image::isMutable({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/Image", "mutable", "Z").await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(name = "getRGB", public)]
    async fn get_rgb(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        rgb_data: ClassInstanceRef<Array<i32>>,
        offset: i32,
        scanlength: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Image::getRGB({this:?}, {rgb_data:?}, {offset}, {scanlength}, {x}, {y}, {width}, {height})");

        let image_width: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Image", "w", "I").await?;
        let image_height: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Image", "h", "I").await?;
        if x < 0 || y < 0 || i64::from(x) + i64::from(width) > i64::from(image_width) || i64::from(y) + i64::from(height) > i64::from(image_height) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "region exceeds image bounds").await);
        }
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        if rgb_data.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "rgbData is null").await);
        }
        if i64::from(scanlength).abs() < i64::from(width) {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "scanlength is smaller than width")
                .await);
        }
        let first_row = i64::from(offset);
        let last_row = first_row + i64::from(height - 1) * i64::from(scanlength);
        let length = jvm.array_length(&rgb_data).await? as i64;
        if first_row.min(last_row) < 0 || first_row.max(last_row) + i64::from(width) > length {
            return Err(jvm
                .exception("java/lang/ArrayIndexOutOfBoundsException", "destination is too small")
                .await);
        }

        let image = Self::image(jvm, &this).await?;
        for row in 0..height {
            let pixels: Vec<i32> = (0..width)
                .map(|column| ArgbPixel::from_color(image.get_pixel(x + column, y + row)) as i32)
                .collect();
            let destination = first_row + i64::from(row) * i64::from(scanlength);
            jvm.store_array(&rgb_data, destination as _, pixels).await?;
        }
        Ok(())
    }

    pub async fn set_graphics_class(jvm: &Jvm, class_name: &str) -> JvmResult<()> {
        let class = jvm.resolve_class(class_name).await?;
        jvm.put_static_field("javax/microedition/lcdui/Image", "graphicsClass", "Ljava/lang/Class;", class.java_class())
            .await
    }

    pub async fn pixel_buffer(jvm: &Jvm, image: &ClassInstanceRef<Image>) -> JvmResult<PixelBuffer> {
        Ok(PixelBuffer {
            pixels: jvm.get_field(image, "javax/microedition/lcdui/Image", "imgData", "[B").await?,
            width: jvm.get_field(image, "javax/microedition/lcdui/Image", "w", "I").await?,
            height: jvm.get_field(image, "javax/microedition/lcdui/Image", "h", "I").await?,
            stride: jvm.get_field(image, "javax/microedition/lcdui/Image", "bpl", "I").await?,
        })
    }

    pub async fn image(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Box<dyn BackendImage>> {
        let width: i32 = jvm.get_field(this, "javax/microedition/lcdui/Image", "w", "I").await?;
        let bpl: i32 = jvm.get_field(this, "javax/microedition/lcdui/Image", "bpl", "I").await?;

        let bytes_per_pixel = bpl / width;

        Ok(match bytes_per_pixel {
            1 => Box::new(JavaImageBuffer::<Rgb332Pixel>::new(jvm, this).await?) as _,
            2 => Box::new(JavaImageBuffer::<Rgb565Pixel>::new(jvm, this).await?) as _,
            4 => Box::new(JavaImageBuffer::<ArgbPixel>::new(jvm, this).await?) as _,
            _ => unimplemented!("Unsupported pixel format: {bytes_per_pixel}"),
        })
    }

    pub async fn canvas(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Box<dyn Canvas>> {
        let width: i32 = jvm.get_field(this, "javax/microedition/lcdui/Image", "w", "I").await?;
        let bpl: i32 = jvm.get_field(this, "javax/microedition/lcdui/Image", "bpl", "I").await?;

        let bytes_per_pixel = bpl / width;

        Ok(match bytes_per_pixel {
            1 => Box::new(ImageBufferCanvas::new(JavaImageBuffer::<Rgb332Pixel>::new(jvm, this).await?)) as _,
            2 => Box::new(ImageBufferCanvas::new(JavaImageBuffer::<Rgb565Pixel>::new(jvm, this).await?)) as _,
            4 => Box::new(ImageBufferCanvas::new(JavaImageBuffer::<ArgbPixel>::new(jvm, this).await?)) as _,
            _ => unimplemented!("Unsupported pixel format: {bytes_per_pixel}"),
        })
    }

    async fn create_image_instance(jvm: &Jvm, width: u32, height: u32, data: &[u8], bytes_per_pixel: u32) -> JvmResult<ClassInstanceRef<Image>> {
        let data_array = jvm.instantiate_array("B", data.len() as _).await?;
        data_array.as_array_instance().unwrap().write(0, data)?;

        Ok(jvm
            .new_class(
                "javax/microedition/lcdui/Image",
                "(II[BI)V",
                (width as i32, height as i32, data_array, (width * bytes_per_pixel) as i32),
            )
            .await?
            .into())
    }
}

struct JavaImageBuffer<T>
where
    T: PixelType,
{
    width: i32,
    height: i32,
    pixels: ClassInstanceRef<Array<i8>>,
    _phantom: PhantomData<T>,
}

impl<T> JavaImageBuffer<T>
where
    T: PixelType,
{
    pub async fn new(jvm: &Jvm, this: &ClassInstanceRef<Image>) -> JvmResult<Self> {
        let pixels = jvm.get_field(this, "javax/microedition/lcdui/Image", "imgData", "[B").await?;

        let width: i32 = jvm.get_field(this, "javax/microedition/lcdui/Image", "w", "I").await?;
        let height: i32 = jvm.get_field(this, "javax/microedition/lcdui/Image", "h", "I").await?;

        Ok(Self {
            width,
            height,
            pixels,
            _phantom: PhantomData,
        })
    }
}

impl<T> BackendImage for JavaImageBuffer<T>
where
    T: PixelType,
{
    fn width(&self) -> u32 {
        self.width as _
    }

    fn height(&self) -> u32 {
        self.height as _
    }

    fn bytes_per_pixel(&self) -> u32 {
        size_of::<T::DataType>() as _
    }

    fn get_pixel(&self, x: i32, y: i32) -> Color {
        let offset = (((y as u32) * self.width() + (x as u32)) * self.bytes_per_pixel()) as usize;

        let mut raw = T::DataType::zeroed();
        self.pixels
            .as_array_instance()
            .unwrap()
            .read(offset, bytemuck::bytes_of_mut(&mut raw))
            .unwrap();

        T::to_color(raw)
    }

    fn get_pixels(&self, x: i32, y: i32, count: u32) -> Vec<Color> {
        let offset = (y as usize * self.width as usize + x as usize) * size_of::<T::DataType>();
        let mut raw = vec![T::DataType::zeroed(); count as usize];
        self.pixels
            .as_array_instance()
            .unwrap()
            .read(offset, bytemuck::cast_slice_mut(&mut raw))
            .unwrap();
        raw.into_iter().map(T::to_color).collect()
    }

    fn raw(&self) -> Cow<'_, [u8]> {
        let size = self.width() * self.height() * self.bytes_per_pixel();
        let mut buffer = vec![0; size as usize];
        self.pixels.as_array_instance().unwrap().read(0, &mut buffer).unwrap();

        Cow::Owned(buffer)
    }

    fn colors(&self) -> Vec<Color> {
        let buffer = self.raw();

        let data: Vec<T::DataType> = bytemuck::pod_collect_to_vec(&buffer);

        data.into_iter().map(T::to_color).collect()
    }
}

impl<T> ImageBuffer for JavaImageBuffer<T>
where
    T: PixelType,
{
    fn put_pixel(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }

        let offset = (((y as u32) * self.width() + (x as u32)) * self.bytes_per_pixel()) as usize;

        let raw = T::from_color(color);
        let raw_bytes = bytemuck::bytes_of(&raw);

        self.pixels.as_array_instance().unwrap().write(offset as _, raw_bytes).unwrap();
    }

    fn put_pixels(&mut self, x: i32, y: i32, width: u32, colors: &[Color]) {
        let start = 0i64.max(-(x as i64));
        let end = (width as i64).min(self.width as i64 - x as i64);
        if start >= end || y >= self.height {
            return;
        }

        let pixels = self.pixels.as_array_instance().unwrap();
        let row_skip = (-(y as i64)).max(0) as usize;
        let rows = colors.chunks(width as usize).skip(row_skip);
        let x = (x as i64 + start) as usize;
        for (y, row) in (y.max(0)..self.height).zip(rows) {
            let end = (end as usize).min(row.len());
            if start as usize >= end {
                continue;
            }

            let offset = (y as usize * self.width as usize + x) * size_of::<T::DataType>();
            let raw = row[start as usize..end].iter().copied().map(T::from_color).collect::<Vec<_>>();
            pixels.write(offset, bytemuck::cast_slice(&raw)).unwrap();
        }
    }

    fn xor_pixel(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }

        let offset = (((y as u32) * self.width() + (x as u32)) * self.bytes_per_pixel()) as usize;

        let mut raw = T::DataType::zeroed();
        self.pixels
            .as_array_instance()
            .unwrap()
            .read(offset, bytemuck::bytes_of_mut(&mut raw))
            .unwrap();

        let raw = T::xor_color(raw, color);
        self.pixels
            .as_array_instance()
            .unwrap()
            .write(offset as _, bytemuck::bytes_of(&raw))
            .unwrap();
    }

    fn xor_pixels(&mut self, x: i32, y: i32, colors: &[Color]) {
        let offset = (y as usize * self.width as usize + x as usize) * size_of::<T::DataType>();
        let mut raw = vec![T::DataType::zeroed(); colors.len()];
        self.pixels
            .as_array_instance()
            .unwrap()
            .read(offset, bytemuck::cast_slice_mut(&mut raw))
            .unwrap();
        for (pixel, color) in raw.iter_mut().zip(colors) {
            if color.a != 0 {
                *pixel = T::xor_color(*pixel, color.xor_source());
            }
        }
        self.pixels
            .as_array_instance()
            .unwrap()
            .write(offset, bytemuck::cast_slice(&raw))
            .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use jvm::JavaError;

    use super::*;

    #[test]
    fn rgb_images_copy_pixels_and_validate_reads() -> wie_util::Result<()> {
        test_utils::run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            let blank: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(II)Ljavax/microedition/lcdui/Image;",
                    (2, 1),
                )
                .await?;
            assert!(
                jvm.invoke_virtual::<_, bool>(&blank, "javax/microedition/lcdui/Image", "isMutable", "()Z", ())
                    .await?
            );
            let blank_pixels = jvm.instantiate_array("I", 2).await?;
            let _: () = jvm
                .invoke_virtual(
                    &blank,
                    "javax/microedition/lcdui/Image",
                    "getRGB",
                    "([IIIIIII)V",
                    (blank_pixels.clone(), 0, 2, 0, 0, 2, 1),
                )
                .await?;
            assert_eq!(jvm.load_array::<i32>(&blank_pixels, 0, 2).await?, [-1, -1]);

            let result = jvm
                .invoke_static::<_, ClassInstanceRef<Image>>(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(II)Ljavax/microedition/lcdui/Image;",
                    (0, 1),
                )
                .await;
            let Err(JavaError::JavaException(exception)) = result else {
                panic!("invalid image creation succeeded")
            };
            assert!(jvm.is_instance(&*exception, "java/lang/IllegalArgumentException"));

            let source = [0x00112233, 0x80445566u32 as i32, 0xff778899u32 as i32, 0xffaabbccu32 as i32];
            let pixels = jvm.instantiate_array("I", source.len()).await?;
            jvm.store_array(&pixels, 0, source).await?;
            for process_alpha in [true, false] {
                let image: ClassInstanceRef<Image> = jvm
                    .invoke_static(
                        "javax/microedition/lcdui/Image",
                        "createRGBImage",
                        "([IIIZ)Ljavax/microedition/lcdui/Image;",
                        (pixels.clone(), 2, 2, process_alpha),
                    )
                    .await?;
                assert!(
                    !jvm.invoke_virtual::<_, bool>(&image, "javax/microedition/lcdui/Image", "isMutable", "()Z", ())
                        .await?
                );
                let graphics = jvm
                    .invoke_virtual::<_, ClassInstanceRef<Graphics>>(
                        &image,
                        "javax/microedition/lcdui/Image",
                        "getGraphics",
                        "()Ljavax/microedition/lcdui/Graphics;",
                        (),
                    )
                    .await;
                let Err(JavaError::JavaException(exception)) = graphics else {
                    panic!("RGB image is mutable")
                };
                assert!(jvm.is_instance(&*exception, "java/lang/IllegalStateException"));

                jvm.store_array(&pixels, 0, [0i32; 4]).await?;
                for (offset, scanlength, positions) in [(1, 3, [1, 2, 4, 5]), (4, -3, [4, 5, 1, 2])] {
                    let output = jvm.instantiate_array("I", 7).await?;
                    jvm.store_array(&output, 0, [-1i32; 7]).await?;
                    let _: () = jvm
                        .invoke_virtual(
                            &image,
                            "javax/microedition/lcdui/Image",
                            "getRGB",
                            "([IIIIIII)V",
                            (output.clone(), offset, scanlength, 0, 0, 2, 2),
                        )
                        .await?;
                    let mut expected = [-1i32; 7];
                    for (position, color) in positions.into_iter().zip(source) {
                        expected[position] = if process_alpha { color } else { color | 0xff000000u32 as i32 };
                    }
                    assert_eq!(jvm.load_array::<i32>(&output, 0, 7).await?, expected);
                }

                let output = jvm.instantiate_array("I", 4).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &image,
                        "javax/microedition/lcdui/Image",
                        "getRGB",
                        "([IIIIIII)V",
                        (output.clone(), 0, 1, 1, 1, 1, 1),
                    )
                    .await?;
                assert_eq!(jvm.load_array::<i32>(&output, 0, 1).await?, [source[3]]);

                for ((x, width, transform), (out_width, out_height), positions) in [
                    ((1, 1, 0), (1, 2), &[1, 3][..]),
                    ((0, 2, 5), (2, 2), &[2, 0, 3, 1][..]),
                    ((1, 1, 6), (2, 1), &[1, 3][..]),
                ] {
                    let region: ClassInstanceRef<Image> = jvm
                        .invoke_static(
                            "javax/microedition/lcdui/Image",
                            "createImage",
                            "(Ljavax/microedition/lcdui/Image;IIIII)Ljavax/microedition/lcdui/Image;",
                            (image.clone(), x, 0, width, 2, transform),
                        )
                        .await?;
                    let _: () = jvm
                        .invoke_virtual(
                            &region,
                            "javax/microedition/lcdui/Image",
                            "getRGB",
                            "([IIIIIII)V",
                            (output.clone(), 0, out_width, 0, 0, out_width, out_height),
                        )
                        .await?;
                    let expected: Vec<i32> = positions
                        .iter()
                        .map(|&position| {
                            if process_alpha {
                                source[position]
                            } else {
                                source[position] | 0xff000000u32 as i32
                            }
                        })
                        .collect();
                    assert_eq!(jvm.load_array::<i32>(&output, 0, expected.len()).await?, expected);
                }
                for (width, transform) in [(2, 0), (1, 8)] {
                    let result = jvm
                        .invoke_static::<_, ClassInstanceRef<Image>>(
                            "javax/microedition/lcdui/Image",
                            "createImage",
                            "(Ljavax/microedition/lcdui/Image;IIIII)Ljavax/microedition/lcdui/Image;",
                            (image.clone(), 1, 0, width, 2, transform),
                        )
                        .await;
                    let Err(JavaError::JavaException(exception)) = result else {
                        panic!("invalid region or transform succeeded")
                    };
                    assert!(jvm.is_instance(&*exception, "java/lang/IllegalArgumentException"));
                }
                jvm.store_array(&output, 0, [42i32; 4]).await?;
                for (offset, scanlength, x, y, width, height, error) in [
                    (0, 2, -1, 0, 1, 1, "java/lang/IllegalArgumentException"),
                    (0, 2, 2, 0, 1, 1, "java/lang/IllegalArgumentException"),
                    (0, 2, 0, 2, 1, 1, "java/lang/IllegalArgumentException"),
                    (0, 1, 0, 0, 2, 1, "java/lang/IllegalArgumentException"),
                    (0, -2, 0, 0, 2, 2, "java/lang/ArrayIndexOutOfBoundsException"),
                    (1, 2, 0, 0, 2, 2, "java/lang/ArrayIndexOutOfBoundsException"),
                ] {
                    let result = jvm
                        .invoke_virtual::<_, ()>(
                            &image,
                            "javax/microedition/lcdui/Image",
                            "getRGB",
                            "([IIIIIII)V",
                            (output.clone(), offset, scanlength, x, y, width, height),
                        )
                        .await;
                    let Err(JavaError::JavaException(exception)) = result else {
                        panic!("invalid read succeeded")
                    };
                    assert!(jvm.is_instance(&*exception, error));
                    assert_eq!(jvm.load_array::<i32>(&output, 0, 4).await?, [42; 4]);
                }
                let null: ClassInstanceRef<Array<i32>> = None.into();
                let _: () = jvm
                    .invoke_virtual(
                        &image,
                        "javax/microedition/lcdui/Image",
                        "getRGB",
                        "([IIIIIII)V",
                        (null.clone(), -1, 0, 0, 0, 0, 2),
                    )
                    .await?;
                let result = jvm
                    .invoke_virtual::<_, ()>(
                        &image,
                        "javax/microedition/lcdui/Image",
                        "getRGB",
                        "([IIIIIII)V",
                        (null, 0, 2, 0, 0, 2, 2),
                    )
                    .await;
                let Err(JavaError::JavaException(exception)) = result else {
                    panic!("null read succeeded")
                };
                assert!(jvm.is_instance(&*exception, "java/lang/NullPointerException"));
                jvm.store_array(&pixels, 0, source).await?;
            }
            let garbage = jvm.instantiate_array("B", 4).await?;
            let stream = jvm.new_class("java/io/ByteArrayInputStream", "([B)V", (garbage,)).await?;
            let result = jvm
                .invoke_static::<_, ClassInstanceRef<Image>>(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(Ljava/io/InputStream;)Ljavax/microedition/lcdui/Image;",
                    (stream,),
                )
                .await;
            let Err(JavaError::JavaException(exception)) = result else {
                panic!("undecodable stream succeeded")
            };
            assert!(jvm.is_instance(&*exception, "java/io/IOException"));
            for (width, height, null, error) in [
                (0, 2, false, "java/lang/IllegalArgumentException"),
                (2, -1, false, "java/lang/IllegalArgumentException"),
                (3, 2, false, "java/lang/ArrayIndexOutOfBoundsException"),
                (2, 2, true, "java/lang/NullPointerException"),
            ] {
                let data: ClassInstanceRef<Array<i32>> = if null { None.into() } else { pixels.clone().into() };
                let result = jvm
                    .invoke_static::<_, ClassInstanceRef<Image>>(
                        "javax/microedition/lcdui/Image",
                        "createRGBImage",
                        "([IIIZ)Ljavax/microedition/lcdui/Image;",
                        (data, width, height, true),
                    )
                    .await;
                let Err(JavaError::JavaException(exception)) = result else {
                    panic!("invalid image creation succeeded")
                };
                assert!(jvm.is_instance(&*exception, error));
            }
            Ok(())
        })
    }

    #[test]
    fn image_can_be_constructed_without_pixel_data() -> wie_util::Result<()> {
        test_utils::run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            let image = jvm.new_class("javax/microedition/lcdui/Image", "()V", ()).await?;
            let width: i32 = jvm
                .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getWidth", "()I", ())
                .await?;
            let height: i32 = jvm
                .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getHeight", "()I", ())
                .await?;
            assert_eq!((width, height), (0, 0));
            Ok(())
        })
    }

    #[test]
    fn lbmp_images_preserve_grayscale_and_transparency_when_drawn() -> wie_util::Result<()> {
        test_utils::run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            for kind in [8u32, 16, 2] {
                for masked in [0u32, 1] {
                    let pixels = match kind {
                        8 => vec![0xe0; 18],
                        16 => [0x00, 0xf8].repeat(18),
                        // Vertical bitplanes: first plane carries the high bit.
                        _ => vec![0xcc, 0xcc, 0, 1, 0xaa, 0xaa, 0, 1],
                    };
                    let size = if kind == 2 { pixels.len() / 2 } else { pixels.len() };
                    let mut data = vec![0];
                    data.extend_from_slice(b"LBMP");
                    for value in [kind, 2, 9, size as u32, masked] {
                        data.extend_from_slice(&value.to_le_bytes());
                    }
                    data.extend_from_slice(&pixels);
                    if masked != 0 {
                        data.extend_from_slice(&[1, 0, 0, 1]);
                    }
                    let array = jvm.instantiate_array("B", data.len()).await?;
                    array.as_array_instance().unwrap().write(0, &data)?;
                    let image: ClassInstanceRef<Image> = jvm
                        .invoke_static(
                            "javax/microedition/lcdui/Image",
                            "createImage",
                            "([BII)Ljavax/microedition/lcdui/Image;",
                            (array, 1, (data.len() - 1) as i32),
                        )
                        .await?;
                    let background = [0xff0000ffu32; 18];
                    let target = Image::create_image_instance(&jvm, 2, 9, bytemuck::cast_slice(&background), 4).await?;
                    let graphics = jvm
                        .new_class(
                            "javax/microedition/lcdui/Graphics",
                            "(Ljavax/microedition/lcdui/Image;)V",
                            (target.clone(),),
                        )
                        .await?;
                    let _: () = jvm
                        .invoke_virtual(
                            &graphics,
                            "javax/microedition/lcdui/Graphics",
                            "drawImage",
                            "(Ljavax/microedition/lcdui/Image;III)V",
                            (image, 0, 0, 0),
                        )
                        .await?;
                    let rendered = Image::image(&jvm, &target).await?;
                    for y in 0..9 {
                        for x in 0..2 {
                            let expected = if masked != 0 && ((x, y) == (0, 0) || (x, y) == (1, 8)) {
                                (255, 0, 0, 255)
                            } else if kind == 2 {
                                let gray = if y == 8 {
                                    if x == 0 { 255 } else { 0 }
                                } else {
                                    255 - (y % 4) as u8 * 85
                                };
                                (255, gray, gray, gray)
                            } else {
                                (255, if kind == 8 { 252 } else { 255 }, 0, 0)
                            };
                            let actual = rendered.get_pixel(x, y);
                            assert_eq!(
                                (actual.a, actual.r, actual.g, actual.b),
                                expected,
                                "type {kind}, mask {masked}, ({x}, {y})"
                            );
                        }
                    }
                }
            }
            Ok(())
        })
    }

    async fn check_pixel_buffer<T: PixelType>(jvm: &Jvm, pixels: [T::DataType; 2]) -> JvmResult<()> {
        let size = size_of::<T::DataType>();
        let image = Image::create_image_instance(jvm, 2, 1, bytemuck::cast_slice(&pixels), size as u32).await?;
        let mut buffer = JavaImageBuffer::<T>::new(jvm, &image).await?;
        let actual = buffer.get_pixel(1, 0);
        let expected = T::to_color(pixels[1]);
        assert_eq!((actual.a, actual.r, actual.g, actual.b), (expected.a, expected.r, expected.g, expected.b));
        let colors = [T::to_color(pixels[1]), T::to_color(pixels[0])];
        buffer.put_pixels(0, 0, 2, &colors);
        assert_eq!(&*buffer.raw(), bytemuck::cast_slice::<_, u8>(&[pixels[1], pixels[0]]));
        let output = jvm.instantiate_array("I", 2).await?;
        let _: () = jvm
            .invoke_virtual(
                &image,
                "javax/microedition/lcdui/Image",
                "getRGB",
                "([IIIIIII)V",
                (output.clone(), 0, 2, 0, 0, 2, 1),
            )
            .await?;
        assert_eq!(
            jvm.load_array::<i32>(&output, 0, 2).await?,
            colors.map(|color| ArgbPixel::from_color(color) as i32)
        );

        let color = Color {
            a: 255,
            r: 127,
            g: 63,
            b: 31,
        };
        buffer.xor_pixel(1, 0, color);
        let expected = [pixels[1], T::xor_color(pixels[0], color)];
        assert_eq!(&*buffer.raw(), bytemuck::cast_slice::<_, u8>(&expected));

        buffer.xor_pixels(0, 0, &[Color { a: 0, ..color }, Color { a: 128, ..color }]);
        let weighted = Color { a: 255, r: 64, g: 32, b: 16 };
        let expected = [expected[0], T::xor_color(expected[1], weighted)];
        assert_eq!(&*buffer.raw(), bytemuck::cast_slice::<_, u8>(&expected));
        assert_eq!(
            buffer.get_pixels(0, 0, 2).into_iter().map(ArgbPixel::from_color).collect::<Vec<_>>(),
            expected.map(|raw| ArgbPixel::from_color(T::to_color(raw)))
        );

        let rows = [pixels[0], pixels[1], pixels[1], pixels[0]];
        let image = Image::create_image_instance(jvm, 2, 2, bytemuck::cast_slice(&rows), size as u32).await?;
        let mut buffer = JavaImageBuffer::<T>::new(jvm, &image).await?;
        assert_eq!(
            buffer.get_pixels(0, 0, 4).into_iter().map(ArgbPixel::from_color).collect::<Vec<_>>(),
            rows.map(|raw| ArgbPixel::from_color(T::to_color(raw)))
        );
        let first = T::to_color(pixels[0]);
        let second = T::to_color(pixels[1]);
        buffer.put_pixels(1, 0, 2, &[first, first, second]);
        let expected = [pixels[0], pixels[0], pixels[1], pixels[1]];
        assert_eq!(&*buffer.raw(), bytemuck::cast_slice::<_, u8>(&expected));

        buffer.put_pixel(2, 0, first);
        buffer.put_pixels(2, 0, 1, &[first]);
        buffer.put_pixel(0, 2, first);
        buffer.put_pixels(0, 2, 1, &[first]);
        assert_eq!(&*buffer.raw(), bytemuck::cast_slice::<_, u8>(&expected));
        Ok(())
    }

    #[test]
    fn java_pixel_buffers_preserve_native_formats() -> wie_util::Result<()> {
        test_utils::run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            check_pixel_buffer::<Rgb332Pixel>(&jvm, [0x13, 0xe7]).await?;
            check_pixel_buffer::<Rgb565Pixel>(&jvm, [0x1234, 0xabcd]).await?;
            check_pixel_buffer::<ArgbPixel>(&jvm, [0x10203040, 0x80abcdef]).await?;
            Ok(())
        })
    }
}
