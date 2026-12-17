use alloc::vec::Vec;
use core::iter;

use bitflags::bitflags;
use bytemuck::{Pod, Zeroable, pod_read_unaligned};
use glam::{DAffine3, DVec3, IVec2, IVec3};

use wie_backend::canvas::Color;

use crate::{bits::Bits, primitive::Blend};

// The layouts this parser reads: version 5 with bit-packed vertices, bit-packed or no normals, polygon format 3
// and bone format 1.
const VERSION: u8 = 5;
const FORMATS: [u8; 4] = [2, 2, 3, 1];
const FORMATS_WITHOUT_NORMALS: [u8; 4] = [2, 0, 3, 1];

// Vertex chunks hold up to 64 vertices whose components all have one of these sizes.
const VERTEX_COMPONENT_BITS: [u32; 4] = [8, 10, 13, 16];

// Normals are stored with 64 = 1.0; an x of -64 marks one of the six axis directions instead, in the order
// observed on a sphere model.
const NORMAL_ONE: i32 = 64;
const NORMAL_AXES: [DVec3; 6] = [DVec3::X, DVec3::Y, DVec3::Z, DVec3::NEG_X, DVec3::NEG_Y, DVec3::NEG_Z];

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Header {
    _magic: [u8; 2],
    version: u8,
    _reserved: u8,
    formats: [u8; 4],
    vertex_count: u16,
    textured_triangles: u16,
    textured_quads: u16,
    bone_count: u16,
    color_triangles: u16,
    color_quads: u16,
    texture_count: u16,
    pattern_count: u16,
    color_count: u16,
}

bitflags! {
    /// A polygon's attributes (BAC 4.2.4.1.3); the bit positions are those observed in model data.
    #[derive(Clone, Copy)]
    pub struct Material: u32 {
        /// Palette index 0 of the texture is transparent.
        const TRANSPARENT = 0x01;
        /// The two-bit blend mode field.
        const BLEND = 0x06;
        const DOUBLE_SIDED = 0x10;
        const LIGHTING = 0x20;
        /// Reflects the effect's sphere texture (the Reflect attribute of the MascotCapsule V3 user's manual p6). The
        /// bit position is inferred from model data, not documented.
        const SPECULAR = 0x40;
    }
}

impl Material {
    const BLEND_NORMAL: u32 = 0;
    const BLEND_HALF: u32 = 0x02;
    const BLEND_ADD: u32 = 0x04;

    pub fn blend(self) -> Blend {
        match (self & Self::BLEND).bits() {
            Self::BLEND_NORMAL => Blend::Normal,
            Self::BLEND_HALF => Blend::Half,
            Self::BLEND_ADD => Blend::Add,
            _ => Blend::Sub,
        }
    }
}

pub enum Paint {
    Color(Color),
    Texture {
        /// Which of the model's textures the face samples.
        index: usize,
        /// Texel coordinates per vertex, origin at the top-left texel.
        coords: [IVec2; 4],
    },
}

/// The patterns of a model drawn besides pattern 0, the base, which is always drawn: bit p selects pattern p, as in
/// MTRA pattern switch lists. Of a model's up to 33 patterns, pattern 32 takes bit 0: the switch list of the one
/// 33-pattern model found sets bits 1-31 in turn and then bit 0, as `1 << 32` gives in Java and C.
#[derive(Clone, Copy)]
pub struct PatternMask(pub u32);

impl PatternMask {
    /// Only the base.
    pub const BASE: Self = Self(0);

    pub fn contains(self, pattern: usize) -> bool {
        pattern == 0 || self.0 & 1u32.wrapping_shl(pattern as u32) != 0
    }
}

pub struct Face {
    /// The entry of the model's pattern table the face belongs to.
    pub pattern: usize,
    pub material: Material,
    /// The first `vertex_count` (3 or 4) entries are used, in order around the polygon.
    pub vertices: [usize; 4],
    pub vertex_count: usize,
    pub paint: Paint,
}

pub struct Bone {
    /// The bone owns the next `vertex_count` vertices in file order.
    pub vertex_count: usize,
    pub parent: Option<usize>,
    pub bind: DAffine3,
}

pub struct Model {
    pub vertices: Vec<IVec3>,
    /// None when the model has no normals; it is then not lit (programming manual §4.6.1).
    pub normals: Option<Vec<DVec3>>,
    pub faces: Vec<Face>,
    pub bones: Vec<Bone>,
}

impl Model {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let header: Header = pod_read_unaligned(data.get(..size_of::<Header>())?);
        if header.version != VERSION || ![FORMATS, FORMATS_WITHOUT_NORMALS].contains(&header.formats) {
            tracing::warn!("Unsupported MBAC version {} formats {:?}", header.version, header.formats);
            return None;
        }
        let count = |value: u16| usize::from(u16::from_le(value));
        let vertex_count = count(header.vertex_count);
        let textured_triangles = count(header.textured_triangles);
        let textured_quads = count(header.textured_quads);
        let bone_count = count(header.bone_count);
        let color_triangles = count(header.color_triangles);
        let color_quads = count(header.color_quads);
        let texture_count = count(header.texture_count);
        let pattern_count = count(header.pattern_count);
        let color_count = count(header.color_count);

        let mut bits = Bits::new(&data[size_of::<Header>()..]);
        // Per pattern, the colour (triangle, quad) counts, then the textured (triangle, quad) counts of each texture.
        // Each polygon block is taken to follow the table's order (by pattern, then texture), all triangles before all
        // quads: on the models with several patterns and textures, this order keeps each pattern's polygons on the
        // same vertices, and texture-major order does not.
        let mut color_groups = [Vec::new(), Vec::new()];
        let mut textured_groups = [Vec::new(), Vec::new()];
        for pattern in 0..pattern_count {
            for group in &mut color_groups {
                group.extend(iter::repeat_n(pattern, bits.unsigned(16) as usize));
            }
            for texture in 0..texture_count {
                for group in &mut textured_groups {
                    group.extend(iter::repeat_n((pattern, texture), bits.unsigned(16) as usize));
                }
            }
        }

        let mut vertices = Vec::with_capacity(vertex_count);
        while vertices.len() < vertex_count {
            let header = bits.unsigned(8);
            let size = VERTEX_COMPONENT_BITS[(header >> 6) as usize];
            for _ in 0..(header & 0x3f) + 1 {
                vertices.push(IVec3::from_array([(); 3].map(|_| bits.signed(size))));
            }
        }
        vertices.truncate(vertex_count);
        bits.align();

        let normals = (header.formats == FORMATS).then(|| {
            (0..vertex_count)
                .map(|_| {
                    let x = bits.signed(7);
                    if x == -NORMAL_ONE {
                        return NORMAL_AXES[bits.unsigned(3) as usize];
                    }
                    let y = bits.signed(7);
                    let z = libm::sqrt(f64::from((NORMAL_ONE * NORMAL_ONE - x * x - y * y).max(0)));
                    // The sign bit set means negative z, as observed on a sphere model.
                    let z = if bits.unsigned(1) == 1 { -z } else { z };
                    DVec3::new(f64::from(x), f64::from(y), z) / f64::from(NORMAL_ONE)
                })
                .collect()
        });
        bits.align();

        let mut faces = Vec::with_capacity(color_triangles + color_quads + textured_triangles + textured_quads);
        if color_triangles + color_quads > 0 {
            let [material_bits, index_bits, color_bits, color_index_bits, _] = [(); 5].map(|_| bits.unsigned(8));
            let palette: Vec<Color> = (0..color_count)
                .map(|_| {
                    let [r, g, b] = [(); 3].map(|_| bits.unsigned(color_bits) as u8);
                    Color { a: 0xff, r, g, b }
                })
                .collect();
            for (index, pattern) in color_groups.concat().into_iter().enumerate() {
                // Colour polygons store the material without the transparency bit, which needs a texture.
                let material = Material::from_bits_retain(bits.unsigned(material_bits) << 1);
                let vertex_count = if index < color_triangles { 3 } else { 4 };
                let mut vertices = [0; 4];
                for vertex in &mut vertices[..vertex_count] {
                    *vertex = bits.unsigned(index_bits) as usize;
                }
                // Quads are stored in strip order, the fourth vertex opposite the first, in every model examined.
                vertices[2..vertex_count].reverse();
                let color = palette[bits.unsigned(color_index_bits) as usize];
                faces.push(Face {
                    pattern,
                    material,
                    vertices,
                    vertex_count,
                    paint: Paint::Color(color),
                });
            }
        }
        if textured_triangles + textured_quads > 0 {
            let [material_bits, index_bits, texture_coord_bits, _] = [(); 4].map(|_| bits.unsigned(8));
            for (index, (pattern, texture)) in textured_groups.concat().into_iter().enumerate() {
                let material = Material::from_bits_retain(bits.unsigned(material_bits));
                let vertex_count = if index < textured_triangles { 3 } else { 4 };
                let mut vertices = [0; 4];
                for vertex in &mut vertices[..vertex_count] {
                    *vertex = bits.unsigned(index_bits) as usize;
                }
                let mut texture_coords = [IVec2::ZERO; 4];
                for coord in &mut texture_coords[..vertex_count] {
                    *coord = IVec2::from_array([(); 2].map(|_| bits.unsigned(texture_coord_bits) as i32));
                }
                // Strip order, as for colour quads.
                vertices[2..vertex_count].reverse();
                texture_coords[2..vertex_count].reverse();
                faces.push(Face {
                    pattern,
                    material,
                    vertices,
                    vertex_count,
                    paint: Paint::Texture {
                        index: texture,
                        coords: texture_coords,
                    },
                });
            }
        }
        // Other bits are ignored.
        if let Some(face) = faces.iter().find(|face| Material::from_bits(face.material.bits()).is_none()) {
            tracing::warn!("Unsupported MBAC material {:#x}", face.material.bits());
        }
        bits.align();

        let bones = (0..bone_count)
            .map(|_| {
                let vertex_count = bits.unsigned(16) as usize;
                let parent = usize::try_from(bits.signed(16)).ok();
                Bone {
                    vertex_count,
                    parent,
                    bind: bits.matrix(),
                }
            })
            .collect();

        Some(Self {
            vertices,
            normals,
            faces,
            bones,
        })
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use bytemuck::{cast, cast_slice};

    use super::*;
    use crate::fixed::Affine;

    // Packs each group of (value, width) fields least significant bit first, padding the group to a byte.
    fn pack(groups: &[&[(i32, u32)]]) -> Vec<u8> {
        let mut data = Vec::new();
        for group in groups {
            let bits: Vec<bool> = group
                .iter()
                .flat_map(|&(value, width)| (0..width).map(move |bit| (value >> bit) & 1 == 1))
                .collect();
            data.extend(bits.chunks(8).map(|byte| byte.iter().rev().fold(0u8, |out, &bit| out << 1 | bit as u8)));
        }
        data
    }

    #[test]
    fn parse_reads_vertices_normals_faces_and_bones() {
        let byte = |value: i32| (value, 8);
        let word = |value: i32| (value, 16);
        let header = [b'M', b'B', 5, 0, 2, 2, 3, 1].map(|value| byte(value.into()));
        // 3 vertices, 2 textured triangles and 1 quad, 1 bone, 2 textures, 2 patterns; then the pattern table: a triangle
        // of each texture in pattern 0, the quad of texture 0 in pattern 1.
        let counts = [3, 2, 1, 1, 0, 0, 2, 2, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, 0, 0].map(word);
        // One chunk of three vertices with 10-bit components.
        let vertices = [
            (0x42, 8),
            (1, 10),
            (-2, 10),
            (3, 10),
            (300, 10),
            (-400, 10),
            (500, 10),
            (-511, 10),
            (0, 10),
            (7, 10),
        ];
        // The +z axis code, (0, 0, -1), and (24, -32, +z) / 64.
        let normals = [(-64, 7), (2, 3), (0, 7), (0, 7), (1, 1), (24, 7), (-32, 7), (0, 1)];
        // Transparent, double-sided and lit, vertices 0-2, texel coordinates (1, 2), (3, 4), (5, 6); then a triangle and
        // a quad with material 0.
        let faces = [
            8, 8, 8, 0, 0x31, 0, 1, 2, 1, 2, 3, 4, 5, 6, 0, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]
        .map(byte);
        let bones = [3, -1, 4096, 0, 0, 10, 0, 4096, 0, 20, 0, 0, 4096, 30].map(word);
        let data = pack(&[&header, &counts, &vertices, &normals, &faces, &bones]);

        let model = Model::parse(&data).unwrap();

        assert_eq!(cast_slice::<_, [i32; 3]>(&model.vertices), [[1, -2, 3], [300, -400, 500], [-511, 0, 7]]);
        assert_eq!(
            model.normals.unwrap(),
            [DVec3::Z, DVec3::NEG_Z, DVec3::new(24.0, -32.0, libm::sqrt(2496.0)) / 64.0]
        );
        let groups: Vec<(usize, usize)> = model
            .faces
            .iter()
            .map(|face| match face.paint {
                Paint::Texture { index, .. } => (face.pattern, index),
                Paint::Color(_) => panic!("textured faces expected"),
            })
            .collect();
        assert_eq!(groups, [(0, 0), (0, 1), (1, 0)]);
        let face = &model.faces[0];
        let material = face.material;
        assert!(material.contains(Material::TRANSPARENT | Material::DOUBLE_SIDED | Material::LIGHTING) && material.blend() == Blend::Normal);
        assert_eq!(face.vertices[..face.vertex_count], [0, 1, 2]);
        let Paint::Texture { coords, .. } = &face.paint else {
            panic!("textured face expected")
        };
        assert_eq!(coords[..3], [IVec2::new(1, 2), IVec2::new(3, 4), IVec2::new(5, 6)]);
        let [bone] = &model.bones[..] else { panic!("one bone expected") };
        assert_eq!((bone.vertex_count, bone.parent), (3, None));
        assert_eq!(
            cast::<_, [i32; 12]>(Affine::from(bone.bind)),
            [4096, 0, 0, 10, 0, 4096, 0, 20, 0, 0, 4096, 30]
        );
    }

    #[test]
    fn parse_reads_models_without_normals() {
        let byte = |value: i32| (value, 8);
        let word = |value: i32| (value, 16);
        let header = [b'M', b'B', 5, 0, 2, 0, 3, 1].map(|value| byte(value.into()));
        let counts = [3, 1, 0, 1, 0, 0, 1, 1, 0, 0, 0, 1, 0].map(word);
        // One chunk of three vertices with 8-bit components.
        let vertices = [2, 1, 2, 3, 4, 5, 6, 7, 8, 9].map(byte);
        let faces = [8, 8, 8, 0, 0x20, 0, 1, 2, 1, 2, 3, 4, 5, 6].map(byte);
        let bones = [3, -1, 4096, 0, 0, 0, 0, 4096, 0, 0, 0, 0, 4096, 0].map(word);
        let data = pack(&[&header, &counts, &vertices, &faces, &bones]);

        let model = Model::parse(&data).unwrap();

        assert!(model.normals.is_none());
        assert_eq!(model.vertices[2], IVec3::new(7, 8, 9));
        assert_eq!(model.faces[0].vertices[..3], [0, 1, 2]);
        assert_eq!(model.bones[0].vertex_count, 3);
    }
}
