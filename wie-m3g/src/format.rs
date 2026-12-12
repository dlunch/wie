mod objects;

use alloc::{borrow::Cow, boxed::Box, format, string::String, vec, vec::Vec};

use adler2::adler32_slice;
use jvm::{ClassInstanceRef, JavaError, Jvm, runtime::JavaIoInputStream};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use wie_backend::canvas::{ArgbPixel, PixelType, decode_image};
use wie_jvm_support::JvmSupport;

use crate::classes::javax::microedition::m3g::{Image2D, Object3D};

use self::Error::Invalid;

#[derive(Debug)]
pub enum Error {
    Invalid,
    Java(JavaError),
}

impl From<JavaError> for Error {
    fn from(error: JavaError) -> Self {
        Self::Java(error)
    }
}

type Result<T> = core::result::Result<T, Error>;
type Object = ClassInstanceRef<Object3D>;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (head, tail) = self.0.split_first_chunk().ok_or(Invalid)?;
        self.0 = tail;
        Ok(*head)
    }

    fn byte(&mut self) -> Result<i32> {
        let [value] = self.take()?;
        Ok(value.into())
    }

    fn boolean(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Invalid),
        }
    }

    fn uint(&mut self) -> Result<usize> {
        let bytes = self.take()?;
        Ok(u32::from_le_bytes(bytes) as usize)
    }

    fn float(&mut self) -> Result<f32> {
        let f = f32::from_le_bytes(self.take()?);
        if !f.is_normal() && f.to_bits() != 0 {
            return Err(Invalid);
        }
        Ok(f)
    }

    fn rgb(&mut self) -> Result<i32> {
        let [r, g, b] = self.take()?;
        Ok(i32::from_be_bytes([0, r, g, b]))
    }

    fn rgba(&mut self) -> Result<i32> {
        let [r, g, b, a] = self.take()?;
        Ok(i32::from_be_bytes([a, r, g, b]))
    }

    fn bytes(&mut self) -> Result<&'a [u8]> {
        let len = self.uint()?;
        self.0.split_off(..len).ok_or(Invalid)
    }

    fn string(&mut self) -> Result<&'a str> {
        let (0, bytes) = self.0.split_last().ok_or(Invalid)? else {
            return Err(Invalid);
        };
        if bytes.contains(&0) {
            return Err(Invalid);
        }
        core::str::from_utf8(bytes).map_err(|_| Invalid)
    }

    fn section(&mut self) -> Result<Cow<'a, [u8]>> {
        let start = self.0;
        let compression = self.byte()?;
        let len = self.uint()?;
        let size = self.uint()?;
        let payload = self.0.split_off(..len.checked_sub(13).ok_or(Invalid)?).ok_or(Invalid)?;
        if self.uint()? != adler32_slice(&start[..len - 4]) as usize {
            return Err(Invalid);
        }
        let data = match compression {
            0 => Cow::Borrowed(payload),
            1 => Cow::Owned(decompress_to_vec_zlib_with_limit(payload, size).map_err(|_| Invalid)?),
            _ => return Err(Invalid),
        };
        if data.len() != size {
            return Err(Invalid);
        }
        Ok(data)
    }

    fn header(data: &'a [u8]) -> Result<(Self, bool)> {
        let mut file = Reader(data.strip_prefix(b"\xabJSR184\xbb\r\n\x1a\n").ok_or(Invalid)?);
        let Cow::Borrowed(section) = file.section()? else { return Err(Invalid) };
        let mut records = Reader(section);
        if records.byte()? != 0 {
            return Err(Invalid);
        }
        let mut header = Reader(records.bytes()?);
        if !records.0.is_empty() || header.take::<2>()? != [1, 0] {
            return Err(Invalid);
        }
        let external = header.boolean()?;
        let size = header.uint()?;
        header.uint()?; // Approximate content size is only a download hint.
        header.string()?;
        let offset = data.len() - file.0.len();
        Ok((Reader(data.get(offset..size).ok_or(Invalid)?), external))
    }
}

fn resolve(base: &str, name: &str) -> Result<String> {
    let mut parts = Vec::new();
    let path = if let Some((scheme, path)) = name.split_once(':') {
        if scheme != "resource" {
            return Err(Invalid);
        }
        path
    } else {
        if !name.starts_with('/')
            && let Some((parent, _)) = base.rsplit_once('/')
        {
            parts.extend(parent.split('/').filter(|s| !s.is_empty()));
        }
        name
    };
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Ok(format!("/{}", parts.join("/")))
}

pub async fn resource(jvm: &Jvm, name: &str, stack: &mut Vec<String>) -> Result<Vec<Object>> {
    let path = resolve(stack.last().map_or("", String::as_str), name)?;
    if stack.contains(&path) {
        return Err(Invalid);
    }
    let stream = JvmSupport::open_resource(jvm, &path).await?.ok_or(Invalid)?;
    let bytes = JavaIoInputStream::read_until_end(jvm, &stream).await;
    let closed: jvm::Result<()> = jvm.invoke_virtual(&stream, "java/io/InputStream", "close", "()V", ()).await;
    let bytes = bytes?;
    closed?;
    stack.push(path);
    let result = decode(jvm, &bytes, stack).await;
    stack.pop();
    result
}

pub async fn decode(jvm: &Jvm, data: &[u8], stack: &mut Vec<String>) -> Result<Vec<Object>> {
    if let Some(chunks) = data.strip_prefix(b"\x89PNG\r\n\x1a\n") {
        let image = decode_image(data).map_err(|_| Invalid)?;
        // The decoder expands the pixels to RGBA. Keep the source color model for Image2D.
        let mut chunks = Reader(chunks);
        let mut color_type = None;
        let mut transparency = false;
        loop {
            let len = u32::from_be_bytes(chunks.take()?) as usize;
            let kind = chunks.take::<4>()?;
            let payload = chunks.0.split_off(..len).ok_or(Invalid)?;
            chunks.take::<4>()?; // CRC
            match &kind {
                b"IHDR" => {
                    let mut header = Reader(payload);
                    let _dimensions = header.take::<8>()?;
                    let [_depth, color] = header.take()?;
                    color_type = Some(color);
                }
                b"tRNS" => {
                    transparency = true;
                    break;
                }
                b"IDAT" => break,
                _ => {}
            }
        }
        let format = match (color_type.ok_or(Invalid)?, transparency) {
            (0, false) => Image2D::LUMINANCE,
            (0, true) | (4, _) => Image2D::LUMINANCE_ALPHA,
            (2 | 3, false) => Image2D::RGB,
            _ => Image2D::RGBA,
        };
        let pixels = image.colors().into_iter().map(|c| ArgbPixel::from_color(c) as i32).collect();
        let object = Image2D::from_pixels(jvm, format, image.width() as i32, image.height() as i32, pixels).await?;
        return Ok(vec![object.into()]);
    }

    let (mut file, mut external) = Reader::header(data)?;
    // Indices 0 and 1 are reserved for null and the file header.
    let mut objects = Objects {
        jvm,
        entries: vec![(Object::new(None), false); 2],
    };
    while !file.0.is_empty() {
        let section = file.section()?;
        let mut records = Reader(&section);
        while !records.0.is_empty() {
            let tag = records.byte()?;
            let mut record = Reader(records.bytes()?);
            let object = if external {
                if tag != 255 {
                    return Err(Invalid);
                }
                let path = record.string()?;
                if stack.is_empty() && !path.contains(':') {
                    return Err(Invalid);
                }
                let roots = Box::pin(resource(jvm, path, stack)).await?;
                roots.into_iter().next().unwrap_or_else(|| Object::new(None))
            } else {
                if matches!(tag, 0 | 255) {
                    return Err(Invalid);
                }
                let object = objects.construct(tag, &mut record).await?;
                if !record.0.is_empty() {
                    return Err(Invalid);
                }
                object
            };
            objects.entries.push((object, true));
        }
        external = false;
    }
    if objects.entries.len() == 2 {
        return Err(Invalid);
    }
    Ok(objects
        .entries
        .into_iter()
        .filter_map(|(object, root)| (root && !object.is_null()).then_some(object))
        .collect())
}

struct Objects<'a> {
    jvm: &'a Jvm,
    entries: Vec<(Object, bool)>,
}
