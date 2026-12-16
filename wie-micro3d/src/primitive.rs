use bitflags::bitflags;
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

bitflags! {
    /// The attribute bits of a command word (PATTR_*).
    #[derive(Clone, Copy, Pod, Zeroable)]
    #[repr(transparent)]
    pub struct PrimitiveAttribute: u32 {
        const LIGHTING = 0x1;
        const COLOR_KEY = 0x10;
        /// The two-bit blend mode field.
        const BLEND = 0x60;
    }
}

impl PrimitiveAttribute {
    const BLEND_NORMAL: u32 = 0;
    const BLEND_HALF: u32 = 0x20;
    const BLEND_ADD: u32 = 0x40;

    pub fn new(color_key: bool, blend: Blend) -> Self {
        let mut attribute = Self::from_bits_retain(match blend {
            Blend::Normal => Self::BLEND_NORMAL,
            Blend::Half => Self::BLEND_HALF,
            Blend::Add => Self::BLEND_ADD,
        });
        attribute.set(Self::COLOR_KEY, color_key);
        attribute
    }

    /// None for subtractive blending (both blend bits).
    pub fn blend(self) -> Option<Blend> {
        match (self & Self::BLEND).bits() {
            Self::BLEND_NORMAL => Some(Blend::Normal),
            Self::BLEND_HALF => Some(Blend::Half),
            Self::BLEND_ADD => Some(Blend::Add),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    Normal,
    Half,
    Add,
}

pub struct Command {
    /// Vertices per primitive: 2 for lines, 3 for triangles, 4 for quads.
    pub vertex_count: usize,
    pub count: usize,
    pub has_normals: bool,
    pub has_texture_coords: bool,
    pub has_colors: bool,
    pub attribute: PrimitiveAttribute,
}

impl Command {
    pub fn decode(word: u32) -> Option<Self> {
        let vertex_count = match word & PRIMITIVE_MASK {
            PRIMITIVE_LINES => 2,
            PRIMITIVE_TRIANGLES => 3,
            PRIMITIVE_QUADS => 4,
            _ => {
                tracing::warn!("Unsupported primitive command {word:#x}");
                return None;
            }
        };
        let attribute = PrimitiveAttribute::from_bits_truncate(word);
        let known = NORMAL_PER_FACE | COLOR_PER_FACE | TEXTURE_COORD | PrimitiveAttribute::all().bits();
        let supported = matches!(word & NORMAL_MASK, 0 | NORMAL_PER_FACE)
            && matches!(word & COLOR_MASK, 0 | COLOR_PER_FACE)
            && matches!(word & TEXTURE_COORD, 0 | TEXTURE_COORD)
            && attribute.blend().is_some()
            && word & FLAGS_MASK & !known == 0;
        if !supported {
            tracing::warn!("Unsupported primitive command {word:#x}");
            return None;
        }

        Some(Self {
            vertex_count,
            count: ((word >> COUNT_SHIFT) & COUNT_MASK) as usize,
            has_normals: word & NORMAL_MASK != 0,
            has_texture_coords: word & TEXTURE_COORD != 0,
            has_colors: word & COLOR_MASK != 0,
            attribute,
        })
    }

    /// Lengths of the coordinate, normal, texture coordinate and colour arrays the command reads: per-vertex
    /// x, y, z, per-face normals, per-vertex u, v and per-face colours (Graphics3D.renderPrimitives).
    pub fn array_lengths(&self) -> [usize; 4] {
        let total_vertices = self.count * self.vertex_count;
        [
            3 * total_vertices,
            if self.has_normals { 3 * self.count } else { 0 },
            if self.has_texture_coords { 2 * total_vertices } else { 0 },
            if self.has_colors { self.count } else { 0 },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_reads_kind_count_data_and_attributes() {
        let textured = Command::decode(0x0402_3201).unwrap();
        assert_eq!((textured.vertex_count, textured.count), (4, 2));
        assert!(textured.attribute.contains(PrimitiveAttribute::LIGHTING) && textured.attribute.blend() == Some(Blend::Normal));
        assert_eq!(textured.array_lengths(), [24, 6, 16, 0]);

        let line = Command::decode(0x0201_0820).unwrap();
        assert_eq!(line.vertex_count, 2);
        assert!(line.attribute.blend() == Some(Blend::Half));
        assert_eq!(line.array_lengths(), [6, 0, 0, 1]);

        // Per-vertex normals, sub blending and points are not drawn.
        assert!(
            [0x0301_0300, 0x0301_0060, 0x0101_0000]
                .iter()
                .all(|&word| Command::decode(word).is_none())
        );
    }
}
