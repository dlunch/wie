use alloc::vec::Vec;
use core::array;

use glam::{Mat3, Mat4, Vec3, Vec4};

use super::{
    fragment::FragmentState,
    lighting::{Light, Material},
    rasterizer::{self, ScreenVertex},
    target::Target,
    texture::TEXTURE_UNITS,
};

pub struct Vertex {
    pub position: Vec4,
    pub color: Vec4,
    pub normal: Vec3,
    /// The s, t and q components of each transformed texture coordinate.
    pub tex_coords: [Vec3; TEXTURE_UNITS],
}

#[derive(Default)]
pub struct VertexState {
    pub model_view: Mat4,
    pub projection: Mat4,
    pub material: Option<Material>,
    pub lights: Vec<Light>,
    pub local_viewer: bool,
    pub two_sided: bool,
    pub flat: bool,
}

#[derive(Clone, Copy)]
struct ClipVertex {
    position: Vec4,
    eye_z: f32,
    colors: [Vec4; 2],
    tex_coords: [Vec3; TEXTURE_UNITS],
}

impl ClipVertex {
    fn intersection(self, other: Self, from: f32, to: f32) -> Self {
        let t = from / (from - to);
        Self {
            position: self.position.lerp(other.position, t),
            eye_z: self.eye_z + (other.eye_z - self.eye_z) * t,
            colors: array::from_fn(|i| self.colors[i].lerp(other.colors[i], t)),
            tex_coords: array::from_fn(|i| self.tex_coords[i].lerp(other.tex_coords[i], t)),
        }
    }
}

pub fn draw(target: &mut Target, vertices: &[Vertex], triangles: &[[usize; 3]], state: &VertexState, fragments: &FragmentState) {
    let transform = state.projection * state.model_view;
    let normal_matrix = state.material.as_ref().map(|_| Mat3::from_mat4(state.model_view).inverse().transpose());
    let vertices: Vec<_> = vertices
        .iter()
        .map(|vertex| {
            let eye = state.model_view * vertex.position;
            let mut colors = [vertex.color; 2];
            if let (Some(material), Some(matrix)) = (&state.material, normal_matrix) {
                let normal = (matrix * vertex.normal).normalize_or_zero();
                colors[0] = material.shade(&state.lights, state.local_viewer, eye.truncate(), normal, vertex.color);
                colors[1] = if state.two_sided {
                    material.shade(&state.lights, state.local_viewer, eye.truncate(), -normal, vertex.color)
                } else {
                    colors[0]
                };
            }
            ClipVertex {
                position: transform * vertex.position,
                eye_z: eye.z,
                colors,
                tex_coords: vertex.tex_coords,
            }
        })
        .collect();

    let viewport = target.viewport;
    let (near, far) = target.depth_range;
    let scale = Vec3::new(viewport.width as f32, -(viewport.height as f32), far - near) * 0.5;
    let origin = Vec3::new(viewport.x as f32 + scale.x, viewport.y as f32 - scale.y, near + scale.z);
    let project = |v: ClipVertex| {
        let inv_w = v.position.w.recip();
        ScreenVertex {
            position: origin + scale * (v.position.truncate() * inv_w),
            inv_w,
            colors: v.colors,
            eye_z: v.eye_z,
            tex_coords: v.tex_coords,
        }
    };

    let mut polygon = Vec::new();
    let mut scratch = Vec::new();
    for triangle in triangles {
        polygon.clear();
        polygon.extend(triangle.map(|i| vertices[i]));
        // The provoking vertex may be removed by clipping.
        if state.flat {
            let colors = polygon[2].colors;
            for v in &mut polygon {
                v.colors = colors;
            }
        }
        clip_polygon(&mut polygon, &mut scratch);
        polygon.retain(|v| v.position.w > 0.0);
        for i in 2..polygon.len() {
            rasterizer::triangle(target, [polygon[0], polygon[i - 1], polygon[i]].map(project), fragments);
        }
    }
}

fn clip_polygon(polygon: &mut Vec<ClipVertex>, scratch: &mut Vec<ClipVertex>) {
    for axis in [Vec4::X, -Vec4::X, Vec4::Y, -Vec4::Y, Vec4::Z, -Vec4::Z] {
        let Some(mut prev) = polygon.last().copied() else { break };
        let plane = Vec4::W + axis;
        let mut from = prev.position.dot(plane);
        scratch.clear();
        for &next in polygon.iter() {
            let to = next.position.dot(plane);
            // Always intersect from inside to outside so adjoining triangles agree exactly.
            if from >= 0.0 && to < 0.0 {
                scratch.push(prev.intersection(next, from, to));
            } else if from < 0.0 && to >= 0.0 {
                scratch.push(next.intersection(prev, to, from));
            }
            if to >= 0.0 {
                scratch.push(next);
            }
            prev = next;
            from = to;
        }
        core::mem::swap(polygon, scratch);
    }
}
