use alloc::{borrow::Cow, vec::Vec};
use core::ffi::CStr;

use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

#[derive(Debug)]
pub struct Invalid;

type Result<T> = core::result::Result<T, Invalid>;

#[derive(Clone, Copy, PartialEq)]
pub enum ObjectType {
    Header,
    AnimationController,
    AnimationTrack,
    Appearance,
    Background,
    Camera,
    CompositingMode,
    Fog,
    PolygonMode,
    Group,
    Image2D,
    TriangleStripArray,
    Light,
    Material,
    Mesh,
    MorphingMesh,
    SkinnedMesh,
    Texture2D,
    Sprite3D,
    KeyframeSequence,
    VertexArray,
    VertexBuffer,
    World,
    ExternalReference,
    Unknown(i32),
}

impl From<i32> for ObjectType {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::Header,
            1 => Self::AnimationController,
            2 => Self::AnimationTrack,
            3 => Self::Appearance,
            4 => Self::Background,
            5 => Self::Camera,
            6 => Self::CompositingMode,
            7 => Self::Fog,
            8 => Self::PolygonMode,
            9 => Self::Group,
            10 => Self::Image2D,
            11 => Self::TriangleStripArray,
            12 => Self::Light,
            13 => Self::Material,
            14 => Self::Mesh,
            15 => Self::MorphingMesh,
            16 => Self::SkinnedMesh,
            17 => Self::Texture2D,
            18 => Self::Sprite3D,
            19 => Self::KeyframeSequence,
            20 => Self::VertexArray,
            21 => Self::VertexBuffer,
            22 => Self::World,
            255 => Self::ExternalReference,
            _ => Self::Unknown(value),
        }
    }
}

enum Compression {
    None,
    Zlib,
}

impl TryFrom<i32> for Compression {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Zlib),
            _ => Err(Invalid),
        }
    }
}

enum VertexEncoding {
    Absolute,
    Delta,
}

impl TryFrom<i32> for VertexEncoding {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self> {
        match value {
            0 => Ok(Self::Absolute),
            1 => Ok(Self::Delta),
            _ => Err(Invalid),
        }
    }
}

pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (head, tail) = self.0.split_first_chunk().ok_or(Invalid)?;
        self.0 = tail;
        Ok(*head)
    }

    pub fn byte(&mut self) -> Result<i32> {
        let [value] = self.take()?;
        Ok(value.into())
    }

    pub fn boolean(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Invalid),
        }
    }

    pub fn uint(&mut self) -> Result<usize> {
        let bytes = self.take()?;
        Ok(u32::from_le_bytes(bytes) as usize)
    }

    pub fn float(&mut self) -> Result<f32> {
        let value = f32::from_le_bytes(self.take()?);
        // The format forbids denormals, infinities, NaN and negative zero.
        if !value.is_normal() && value.to_bits() != 0 {
            return Err(Invalid);
        }
        Ok(value)
    }

    pub fn rgb(&mut self) -> Result<i32> {
        let [r, g, b] = self.take()?;
        Ok(i32::from_be_bytes([0, r, g, b]))
    }

    pub fn rgba(&mut self) -> Result<i32> {
        let [r, g, b, a] = self.take()?;
        Ok(i32::from_be_bytes([a, r, g, b]))
    }

    pub fn bytes(&mut self) -> Result<&'a [u8]> {
        let len = self.uint()?;
        self.0.split_off(..len).ok_or(Invalid)
    }

    pub fn section(&mut self) -> Result<Cow<'a, [u8]>> {
        let compression = Compression::try_from(self.byte()?)?;
        let total_length = self.uint()?;
        let uncompressed_length = self.uint()?;
        // The total length also counts the 9-byte section header and the 4-byte checksum.
        let payload_length = total_length.checked_sub(13).ok_or(Invalid)?;
        let payload = self.0.split_off(..payload_length).ok_or(Invalid)?;
        self.uint()?; // Section checksum
        if uncompressed_length == 0 {
            return Ok(Cow::Borrowed(&[]));
        }
        match compression {
            Compression::None => Ok(Cow::Borrowed(payload)),
            Compression::Zlib => {
                let objects = decompress_to_vec_zlib_with_limit(payload, uncompressed_length).map_err(|_| Invalid)?;
                Ok(Cow::Owned(objects))
            }
        }
    }

    pub fn header(data: &'a [u8]) -> Result<(Self, bool)> {
        let mut file = Reader(data.strip_prefix(b"\xabJSR184\xbb\r\n\x1a\n").ok_or(Invalid)?);
        // The header section is never compressed and holds only the header object.
        let Cow::Borrowed(section) = file.section()? else { return Err(Invalid) };
        let mut records = Reader(section);
        if ObjectType::from(records.byte()?) != ObjectType::Header {
            return Err(Invalid);
        }
        let mut header = Reader(records.bytes()?);
        if !records.0.is_empty() {
            return Err(Invalid);
        }
        let version = header.take::<2>()?;
        if version != [1, 0] {
            return Err(Invalid);
        }
        let external = header.boolean()?;
        let total_file_size = header.uint()?;
        header.uint()?; // Approximate content size is only a download hint.
        CStr::from_bytes_until_nul(header.0).map_err(|_| Invalid)?;
        let offset = data.len() - file.0.len();
        Ok((Reader(data.get(offset..total_file_size).ok_or(Invalid)?), external))
    }

    pub fn matrix(&mut self) -> Result<[f32; 16]> {
        let mut values = [0.0; 16];
        for value in &mut values {
            *value = self.float()?;
        }
        Ok(values)
    }

    pub fn vertices(&mut self, size: i32, components: i32, count: i32, encoding: i32) -> Result<Vec<i16>> {
        let encoding = VertexEncoding::try_from(encoding)?;
        let components = components as usize;
        let mut values = Vec::new();
        for index in 0..count as usize * components {
            let mut value = if size == 1 {
                self.byte()? as i8 as i16
            } else {
                i16::from_le_bytes(self.take()?)
            };
            // Delta-encoded components add to the same component of the previous vertex and wrap at the component size.
            if matches!(encoding, VertexEncoding::Delta) && index >= components {
                value = value.wrapping_add(values[index - components]);
                if size == 1 {
                    value = value as i8 as i16;
                }
            }
            values.push(value);
        }
        Ok(values)
    }
}
