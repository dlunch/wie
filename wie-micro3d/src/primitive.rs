use core::mem::size_of;

use bitflags::bitflags;
use bytemuck::{Pod, Zeroable};
use glam::IVec2;

use crate::fixed::Angle;

// A drawPrimitive command word holds the primitive type in bits 24-31, the primitive count in bits 16-23 and
// data and attribute flags below (MascotCapsule v3 Graphics3D PRIMITVE_*, PDATA_* and PATTR_* constants).
const PRIMITIVE_MASK: u32 = 0xff00_0000;
const PRIMITIVE_POINTS: u32 = 0x0100_0000;
const PRIMITIVE_LINES: u32 = 0x0200_0000;
const PRIMITIVE_TRIANGLES: u32 = 0x0300_0000;
const PRIMITIVE_QUADS: u32 = 0x0400_0000;
const PRIMITIVE_POINT_SPRITES: u32 = 0x0500_0000;
const COUNT_SHIFT: u32 = 16;
const COUNT_MASK: u32 = 0xff;
const NORMAL_MASK: u32 = 0x300;
const NORMAL_PER_FACE: u32 = 0x200;
const NORMAL_PER_VERTEX: u32 = 0x300;
const COLOR_MASK: u32 = 0xc00;
const COLOR_PER_COMMAND: u32 = 0x400;
const COLOR_PER_FACE: u32 = 0x800;
const TEXTURE_MASK: u32 = 0x3000;
const TEXTURE_COORD: u32 = 0x3000;
const SPRITE_PARAMS_PER_COMMAND: u32 = 0x1000;
const SPRITE_PARAMS_PER_FACE: u32 = 0x2000;
const SPRITE_PARAMS_PER_VERTEX: u32 = 0x3000;
const SPHERE_MAP: u32 = 0x2;
// Flag bits that no PDATA_* or PATTR_* constant defines.
const UNDOCUMENTED: u32 = 0xc08c;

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
    const BLEND_SUB: u32 = 0x60;

    pub fn new(color_key: bool, blend: Blend) -> Self {
        let mut attribute = Self::from_bits_retain(match blend {
            Blend::Normal => Self::BLEND_NORMAL,
            Blend::Half => Self::BLEND_HALF,
            Blend::Add => Self::BLEND_ADD,
            Blend::Sub => Self::BLEND_SUB,
        });
        attribute.set(Self::COLOR_KEY, color_key);
        attribute
    }

    pub fn blend(self) -> Blend {
        match (self & Self::BLEND).bits() {
            Self::BLEND_NORMAL => Blend::Normal,
            Self::BLEND_HALF => Blend::Half,
            Self::BLEND_ADD => Blend::Add,
            _ => Blend::Sub,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    Normal,
    Half,
    Add,
    /// The destination minus the source.
    Sub,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Primitive {
    Points,
    Lines,
    Triangles,
    Quads,
    /// Textured rectangles facing the viewer, one per vertex.
    PointSprites,
}

impl Primitive {
    pub fn vertex_count(self) -> usize {
        match self {
            Self::Points | Self::PointSprites => 1,
            Self::Lines => 2,
            Self::Triangles => 3,
            Self::Quads => 4,
        }
    }
}

/// How often an array of a command supplies an element.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Frequency {
    None,
    PerCommand,
    PerPrimitive,
    PerVertex,
}

impl Frequency {
    /// The number of elements for `primitives` primitives with `vertices` vertices in all.
    pub fn count(self, primitives: usize, vertices: usize) -> usize {
        match self {
            Self::None => 0,
            Self::PerCommand => 1,
            Self::PerPrimitive => primitives,
            Self::PerVertex => vertices,
        }
    }

    /// The element for `vertex` of `primitive`, both counted from the start of the command.
    pub fn index(self, primitive: usize, vertex: usize) -> usize {
        match self {
            Self::None | Self::PerCommand => 0,
            Self::PerPrimitive => primitive,
            Self::PerVertex => vertex,
        }
    }
}

bitflags! {
    /// The display flags of a point sprite (POINT_SPRITE_*).
    #[derive(Clone, Copy, Pod, Zeroable)]
    #[repr(transparent)]
    pub struct SpriteFlags: i32 {
        /// The size is in pixels instead of model units.
        const PIXEL_SIZE = 1;
        /// The size does not shrink with depth in a perspective projection.
        const NO_PERSPECTIVE = 2;
    }
}

/// The parameters of a point sprite, in place of texture coordinates (Graphics3D.renderPrimitives).
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Sprite {
    pub size: IVec2,
    pub angle: Angle,
    /// The texel coordinates at the upper-left and the lower-right corner.
    pub texture_coords: [IVec2; 2],
    pub flags: SpriteFlags,
}

pub struct Command {
    pub primitive: Primitive,
    pub count: usize,
    pub normals: Frequency,
    /// Texture coordinates of polygons, or the parameters of point sprites.
    pub texture_coords: Frequency,
    pub colors: Frequency,
    pub attribute: PrimitiveAttribute,
}

impl Command {
    pub fn decode(word: u32) -> Option<Self> {
        let Some(command) = Self::decode_documented(word) else {
            tracing::warn!("Unsupported primitive command {word:#x}");
            return None;
        };
        if word & UNDOCUMENTED != 0 {
            tracing::warn!("Ignored undocumented bits {:#x} of primitive command {word:#x}", word & UNDOCUMENTED);
        }
        Some(command)
    }

    fn decode_documented(word: u32) -> Option<Self> {
        let primitive = match word & PRIMITIVE_MASK {
            PRIMITIVE_POINTS => Primitive::Points,
            PRIMITIVE_LINES => Primitive::Lines,
            PRIMITIVE_TRIANGLES => Primitive::Triangles,
            PRIMITIVE_QUADS => Primitive::Quads,
            PRIMITIVE_POINT_SPRITES => Primitive::PointSprites,
            _ => return None,
        };
        let normals = match word & NORMAL_MASK {
            0 => Frequency::None,
            NORMAL_PER_FACE => Frequency::PerPrimitive,
            NORMAL_PER_VERTEX => Frequency::PerVertex,
            _ => return None,
        };
        let colors = match word & COLOR_MASK {
            0 => Frequency::None,
            COLOR_PER_COMMAND => Frequency::PerCommand,
            COLOR_PER_FACE => Frequency::PerPrimitive,
            _ => return None,
        };
        let texture_coords = match (primitive, word & TEXTURE_MASK) {
            (Primitive::PointSprites, SPRITE_PARAMS_PER_COMMAND) => Frequency::PerCommand,
            (Primitive::PointSprites, SPRITE_PARAMS_PER_FACE) => Frequency::PerPrimitive,
            (Primitive::PointSprites, SPRITE_PARAMS_PER_VERTEX) => Frequency::PerVertex,
            (Primitive::PointSprites, _) => return None,
            (_, 0) => Frequency::None,
            (_, TEXTURE_COORD) => Frequency::PerVertex,
            _ => return None,
        };
        if word & SPHERE_MAP != 0 {
            return None;
        }

        Some(Self {
            primitive,
            count: ((word >> COUNT_SHIFT) & COUNT_MASK) as usize,
            normals,
            texture_coords,
            colors,
            attribute: PrimitiveAttribute::from_bits_truncate(word),
        })
    }

    /// Lengths of the coordinate, normal, texture coordinate and colour arrays the command reads: x, y, z per
    /// vertex, x, y, z per normal, u, v per texture coordinate or a `Sprite` per sprite parameter set, and one
    /// colour each (Graphics3D.renderPrimitives).
    pub fn array_lengths(&self) -> [usize; 4] {
        let vertices = self.count * self.primitive.vertex_count();
        let texture_coord_size = if self.primitive == Primitive::PointSprites {
            size_of::<Sprite>() / size_of::<i32>()
        } else {
            2
        };
        [
            3 * vertices,
            3 * self.normals.count(self.count, vertices),
            texture_coord_size * self.texture_coords.count(self.count, vertices),
            self.colors.count(self.count, vertices),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_reads_kind_count_data_and_attributes() {
        let textured = Command::decode(0x0402_3201).unwrap();
        assert!(textured.primitive == Primitive::Quads && textured.count == 2);
        assert!(textured.attribute.contains(PrimitiveAttribute::LIGHTING) && textured.attribute.blend() == Blend::Normal);
        assert_eq!(textured.array_lengths(), [24, 6, 16, 0]);

        let line = Command::decode(0x0201_0820).unwrap();
        assert!(line.primitive == Primitive::Lines && line.attribute.blend() == Blend::Half);
        assert_eq!(line.array_lengths(), [6, 0, 0, 1]);

        let smooth = Command::decode(0x0302_3301).unwrap();
        assert_eq!(smooth.array_lengths(), [18, 18, 12, 0]);

        let points = Command::decode(0x0103_0400).unwrap();
        assert_eq!(points.array_lengths(), [9, 0, 0, 1]);

        // The undocumented bit 0x8 is ignored; one parameter set serves every sprite.
        let sprites = Command::decode(0x0503_1068).unwrap();
        assert!(sprites.primitive == Primitive::PointSprites && sprites.attribute.blend() == Blend::Sub);
        assert_eq!(sprites.array_lengths(), [9, 0, 8, 0]);
        assert_eq!(Command::decode(0x0502_2000).unwrap().array_lengths(), [6, 0, 16, 0]);

        // Sphere maps, sprites without parameters and per-vertex colours are not drawn.
        assert!(
            [0x0301_0002, 0x0501_0000, 0x0301_0c00]
                .iter()
                .all(|&word| Command::decode(word).is_none())
        );
    }
}
