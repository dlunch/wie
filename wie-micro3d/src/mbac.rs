use alloc::vec::Vec;

use glam::{DAffine3, DVec3, IVec3};

use wie_backend::canvas::Color;

use crate::{
    bits::Bits,
    fixed::{Affine, AffineRow, Fixed, FixedVector},
    primitive::Blend,
};

// The layout this parser reads: version 5 with bit-packed vertices and normals, polygon format 3 and bone
// format 1.
const VERSION: u8 = 5;
const FORMATS: [u8; 4] = [2, 2, 3, 1];
const HEADER_BITS: usize = 64;

// Vertex chunks hold up to 64 vertices whose components all have one of these sizes.
const VERTEX_COMPONENT_BITS: [u32; 4] = [8, 10, 13, 16];

// Normals are stored with 64 = 1.0; an x of -64 marks one of the six axis directions instead, in the order
// observed on a sphere model.
const NORMAL_ONE: i32 = 64;
const NORMAL_AXES: [[i32; 3]; 6] = [[1, 0, 0], [0, 1, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0], [0, 0, -1]];

/// A polygon's attributes (BAC 4.2.4.1.3: transparent, blend mode, double-sided, lighting); the bit positions
/// are those observed in model data.
#[derive(Clone, Copy)]
pub struct Material(u32);

impl Material {
    const TRANSPARENT: u32 = 0x01;
    const BLEND_MASK: u32 = 0x06;
    const BLEND_HALF: u32 = 0x02;
    const BLEND_ADD: u32 = 0x04;
    const DOUBLE_SIDED: u32 = 0x10;
    const LIGHTING: u32 = 0x20;
    const KNOWN: u32 = Self::TRANSPARENT | Self::BLEND_MASK | Self::DOUBLE_SIDED | Self::LIGHTING;

    /// Palette index 0 of the texture is transparent.
    pub fn transparent(self) -> bool {
        self.0 & Self::TRANSPARENT != 0
    }

    pub fn blend(self) -> Blend {
        match self.0 & Self::BLEND_MASK {
            Self::BLEND_HALF => Blend::HALF,
            Self::BLEND_ADD => Blend::ADD,
            _ => Blend::NORMAL,
        }
    }

    pub fn double_sided(self) -> bool {
        self.0 & Self::DOUBLE_SIDED != 0
    }

    pub fn lighting(self) -> bool {
        self.0 & Self::LIGHTING != 0
    }

    /// Subtractive blending and the other bits (such as specular) are not drawn.
    fn supported(self) -> bool {
        self.0 & !Self::KNOWN == 0 && self.0 & Self::BLEND_MASK != Self::BLEND_MASK
    }
}

pub enum Paint {
    Color(Color),
    /// Texel coordinates per vertex, origin at the top-left texel.
    Texture([[i32; 2]; 4]),
}

pub struct Face {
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
    pub normals: Vec<FixedVector>,
    pub faces: Vec<Face>,
    pub bones: Vec<Bone>,
}

impl Model {
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data[2] != VERSION || data[4..8] != FORMATS {
            tracing::warn!("Unsupported MBAC version {} formats {:?}", data[2], &data[4..8]);
            return None;
        }

        let mut bits = Bits::new(data);
        bits.skip(HEADER_BITS);
        let [vertex_count, textured_triangles, textured_quads, bone_count, color_triangles, color_quads] =
            [(); 6].map(|_| bits.unsigned(16) as usize);
        let [texture_count, pattern_count, color_count] = [(); 3].map(|_| bits.unsigned(16) as usize);
        if texture_count > 1 || pattern_count > 1 {
            tracing::warn!("MBAC with {texture_count} textures and {pattern_count} patterns: all are drawn with the first texture");
        }
        // Per pattern, the colour polygon counts and the textured polygon counts of each texture.
        bits.skip(pattern_count * (1 + texture_count) * 2 * 16);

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

        let normals = (0..vertex_count)
            .map(|_| {
                let x = bits.signed(7);
                let normal = if x == -NORMAL_ONE {
                    NORMAL_AXES[bits.unsigned(3) as usize].map(|component| f64::from(component * NORMAL_ONE))
                } else {
                    let y = bits.signed(7);
                    let z = libm::sqrt(f64::from((NORMAL_ONE * NORMAL_ONE - x * x - y * y).max(0)));
                    // The sign bit set means negative z, as observed on a sphere model.
                    let z = if bits.unsigned(1) == 1 { -z } else { z };
                    [f64::from(x), f64::from(y), z]
                };
                FixedVector::from(DVec3::from_array(normal) / f64::from(NORMAL_ONE))
            })
            .collect();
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
            for index in 0..color_triangles + color_quads {
                // Colour polygons store the material without the transparency bit, which needs a texture.
                let material = Material(bits.unsigned(material_bits) << 1);
                let vertex_count = if index < color_triangles { 3 } else { 4 };
                let mut vertices = [0; 4];
                for vertex in &mut vertices[..vertex_count] {
                    *vertex = bits.unsigned(index_bits) as usize;
                }
                // Quads are stored in strip order, the fourth vertex opposite the first, in every model examined.
                vertices[2..vertex_count].reverse();
                let color = palette[bits.unsigned(color_index_bits) as usize];
                faces.push(Face {
                    material,
                    vertices,
                    vertex_count,
                    paint: Paint::Color(color),
                });
            }
        }
        if textured_triangles + textured_quads > 0 {
            let [material_bits, index_bits, texture_coord_bits, _] = [(); 4].map(|_| bits.unsigned(8));
            for index in 0..textured_triangles + textured_quads {
                let material = Material(bits.unsigned(material_bits));
                let vertex_count = if index < textured_triangles { 3 } else { 4 };
                let mut vertices = [0; 4];
                for vertex in &mut vertices[..vertex_count] {
                    *vertex = bits.unsigned(index_bits) as usize;
                }
                let mut texture_coords = [[0; 2]; 4];
                for coord in &mut texture_coords[..vertex_count] {
                    *coord = [(); 2].map(|_| bits.unsigned(texture_coord_bits) as i32);
                }
                // Strip order, as for colour quads.
                vertices[2..vertex_count].reverse();
                texture_coords[2..vertex_count].reverse();
                faces.push(Face {
                    material,
                    vertices,
                    vertex_count,
                    paint: Paint::Texture(texture_coords),
                });
            }
        }
        if let Some(face) = faces.iter().find(|face| !face.material.supported()) {
            tracing::warn!("Unsupported MBAC material {:#x}", face.material.0);
        }
        bits.align();

        let bones = (0..bone_count)
            .map(|_| {
                let vertex_count = bits.unsigned(16) as usize;
                let parent = usize::try_from(bits.signed(16)).ok();
                Bone {
                    vertex_count,
                    parent,
                    bind: matrix(&mut bits),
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

/// A 3x4 matrix as 12 signed 16-bit row-major elements, rotation 4096 = 1.0 and translation in model units.
pub fn matrix(bits: &mut Bits) -> DAffine3 {
    let rows = [(); 3].map(|_| {
        let rotation = [(); 3].map(|_| Fixed(bits.signed(16)));
        AffineRow {
            rotation,
            translation: bits.signed(16),
        }
    });
    Affine { rows }.into()
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use bytemuck::{cast, cast_slice};

    use super::*;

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
        // 3 vertices, 1 textured triangle, 1 bone, 1 texture, 1 pattern; then the pattern table.
        let counts = [3, 1, 0, 1, 0, 0, 1, 1, 0, 0, 0, 1, 0].map(word);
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
        // Transparent, double-sided and lit, vertices 0-2, texel coordinates (1, 2), (3, 4), (5, 6).
        let faces = [8, 8, 8, 0, 0x31, 0, 1, 2, 1, 2, 3, 4, 5, 6].map(byte);
        let bones = [3, -1, 4096, 0, 0, 10, 0, 4096, 0, 20, 0, 0, 4096, 30].map(word);
        let data = pack(&[&header, &counts, &vertices, &normals, &faces, &bones]);

        let model = Model::parse(&data).unwrap();

        assert_eq!(cast_slice::<_, [i32; 3]>(&model.vertices), [[1, -2, 3], [300, -400, 500], [-511, 0, 7]]);
        assert_eq!(
            cast_slice::<_, [i32; 3]>(&model.normals),
            [[0, 0, 4096], [0, 0, -4096], [1536, -2048, 3197]]
        );
        let [face] = &model.faces[..] else { panic!("one face expected") };
        let material = face.material;
        assert!(material.transparent() && material.double_sided() && material.lighting() && material.blend() == Blend::NORMAL);
        assert_eq!(face.vertices[..face.vertex_count], [0, 1, 2]);
        assert!(matches!(face.paint, Paint::Texture([[1, 2], [3, 4], [5, 6], _])));
        let [bone] = &model.bones[..] else { panic!("one bone expected") };
        assert_eq!((bone.vertex_count, bone.parent), (3, None));
        assert_eq!(
            cast::<_, [i32; 12]>(Affine::from(bone.bind)),
            [4096, 0, 0, 10, 0, 4096, 0, 20, 0, 0, 4096, 30]
        );
    }
}
