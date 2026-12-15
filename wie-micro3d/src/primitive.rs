use bytemuck::{Pod, Zeroable};

// A drawPrimitive command word holds the primitive type in bits 24-31, the primitive count in bits 16-23 and
// data and attribute flags below (MascotCapsule v3 Graphics3D PRIMITVE_*, PDATA_* and PATTR_* constants).
const PRIMITIVE_MASK: u32 = 0xff00_0000;
const PRIMITIVE_LINES: u32 = 0x0200_0000;
const PRIMITIVE_TRIANGLES: u32 = 0x0300_0000;
const PRIMITIVE_QUADS: u32 = 0x0400_0000;
const COUNT_SHIFT: u32 = 16;
const COUNT_MASK: u32 = 0xff;
const FLAGS_MASK: u32 = 0xffff;
const NORMAL_MASK: u32 = 0x300;
const NORMAL_PER_FACE: u32 = 0x200;
const COLOR_MASK: u32 = 0xc00;
const COLOR_PER_FACE: u32 = 0x800;
const TEXTURE_COORD: u32 = 0x3000;
const ATTRIBUTE_LIGHTING: u32 = 0x1;
const ATTRIBUTE_COLOR_KEY: u32 = 0x10;
const BLEND_MASK: u32 = 0x60;
const ATTRIBUTE_MASK: u32 = ATTRIBUTE_LIGHTING | ATTRIBUTE_COLOR_KEY | BLEND_MASK;

/// The attribute bits of a command word (PATTR_*).
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(transparent)]
pub struct PrimitiveAttribute(u32);

impl PrimitiveAttribute {
    pub fn lighting(self) -> bool {
        self.0 & ATTRIBUTE_LIGHTING != 0
    }

    pub fn color_key(self) -> bool {
        self.0 & ATTRIBUTE_COLOR_KEY != 0
    }

    pub fn blend(self) -> Blend {
        Blend(self.0 & BLEND_MASK)
    }

    /// The same attributes without blending.
    pub fn opaque(self) -> Self {
        Self(self.0 & !BLEND_MASK)
    }
}

/// A blend mode, as its command word bits.
#[derive(Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(transparent)]
pub struct Blend(u32);

impl Blend {
    pub const NORMAL: Self = Self(0);
    pub const HALF: Self = Self(0x20);
    pub const ADD: Self = Self(0x40);
}

pub struct Command {
    /// 2 for lines, 3 for triangles, 4 for quads.
    pub vertices: usize,
    pub count: usize,
    pub normals: bool,
    pub texture_coords: bool,
    pub colors: bool,
    pub attribute: PrimitiveAttribute,
}

impl Command {
    pub fn decode(word: u32) -> Option<Self> {
        let vertices = match word & PRIMITIVE_MASK {
            PRIMITIVE_LINES => 2,
            PRIMITIVE_TRIANGLES => 3,
            PRIMITIVE_QUADS => 4,
            _ => 0,
        };
        let attribute = PrimitiveAttribute(word & ATTRIBUTE_MASK);
        let known = NORMAL_PER_FACE | COLOR_PER_FACE | TEXTURE_COORD | ATTRIBUTE_MASK;
        let supported = vertices != 0
            && matches!(word & NORMAL_MASK, 0 | NORMAL_PER_FACE)
            && matches!(word & COLOR_MASK, 0 | COLOR_PER_FACE)
            && matches!(word & TEXTURE_COORD, 0 | TEXTURE_COORD)
            && matches!(attribute.blend(), Blend::NORMAL | Blend::HALF | Blend::ADD)
            && word & FLAGS_MASK & !known == 0;
        if !supported {
            tracing::warn!("Unsupported primitive command {word:#x}");
            return None;
        }

        Some(Self {
            vertices,
            count: ((word >> COUNT_SHIFT) & COUNT_MASK) as usize,
            normals: word & NORMAL_MASK != 0,
            texture_coords: word & TEXTURE_COORD != 0,
            colors: word & COLOR_MASK != 0,
            attribute,
        })
    }

    /// Lengths of the coordinate, normal, texture coordinate and colour arrays the command reads: per-vertex
    /// x, y, z, per-face normals, per-vertex u, v and per-face colours (Graphics3D.renderPrimitives).
    pub fn array_lengths(&self) -> [usize; 4] {
        let vertices = self.count * self.vertices;
        [
            3 * vertices,
            if self.normals { 3 * self.count } else { 0 },
            if self.texture_coords { 2 * vertices } else { 0 },
            if self.colors { self.count } else { 0 },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_reads_kind_count_data_and_attributes() {
        let textured = Command::decode(0x0402_3201).unwrap();
        assert_eq!((textured.vertices, textured.count, textured.attribute.lighting()), (4, 2, true));
        assert!(textured.attribute.blend() == Blend::NORMAL);
        assert_eq!(textured.array_lengths(), [24, 6, 16, 0]);

        let line = Command::decode(0x0201_0820).unwrap();
        assert_eq!(line.vertices, 2);
        assert!(line.attribute.blend() == Blend::HALF);
        assert_eq!(line.array_lengths(), [6, 0, 0, 1]);

        // Per-vertex normals, sub blending and points are not drawn.
        assert!(
            [0x0301_0300, 0x0301_0060, 0x0101_0000]
                .iter()
                .all(|&word| Command::decode(word).is_none())
        );
    }
}
