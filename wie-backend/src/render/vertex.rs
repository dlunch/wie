use alloc::vec::Vec;
use core::array;

use glam::{Mat4, Vec3, Vec4};

use super::{
    fragment::FragmentState,
    rasterizer::{self, ScreenVertex},
    target::Target,
    texture::TEXTURE_UNITS,
};

#[derive(Clone, Copy)]
pub struct Vertex {
    pub position: Vec4,
    pub color: Vec4,
    /// The s, t and q components of each transformed texture coordinate.
    pub tex_coords: [Vec3; TEXTURE_UNITS],
}

impl Vertex {
    fn intersection(self, other: Self, from: f32, to: f32) -> Self {
        let t = from / (from - to);
        Self {
            position: self.position.lerp(other.position, t),
            color: self.color.lerp(other.color, t),
            tex_coords: array::from_fn(|i| self.tex_coords[i].lerp(other.tex_coords[i], t)),
        }
    }
}

/// Triangles index the supplied scratch vertices, which are transformed in place.
pub fn draw(target: &mut Target, vertices: &mut [Vertex], triangles: &[[usize; 3]], transform: Mat4, state: &FragmentState) {
    for vertex in vertices.iter_mut() {
        vertex.position = transform * vertex.position;
    }

    let viewport = target.viewport;
    let scale = Vec3::new(viewport.width as f32, -(viewport.height as f32), 1.0) * 0.5;
    let origin = Vec3::new(viewport.x as f32, viewport.y as f32, 0.0) + scale.abs();
    let project = |v: Vertex| {
        let inv_w = v.position.w.recip();
        ScreenVertex {
            position: origin + scale * (v.position.truncate() * inv_w),
            inv_w,
            color: v.color,
            tex_coords: v.tex_coords,
        }
    };

    let mut polygon = Vec::new();
    let mut output = Vec::new();
    for triangle in triangles {
        polygon.clear();
        polygon.extend(triangle.map(|i| vertices[i]));
        for axis in [Vec4::X, -Vec4::X, Vec4::Y, -Vec4::Y, Vec4::Z, -Vec4::Z] {
            let Some(mut prev) = polygon.last().copied() else { break };
            let plane = Vec4::W + axis;
            let mut from = prev.position.dot(plane);
            output.clear();
            for &next in &polygon {
                let to = next.position.dot(plane);
                // Always intersect from inside to outside so adjoining triangles agree exactly.
                if from >= 0.0 && to < 0.0 {
                    output.push(prev.intersection(next, from, to));
                } else if from < 0.0 && to >= 0.0 {
                    output.push(next.intersection(prev, to, from));
                }
                if to >= 0.0 {
                    output.push(next);
                }
                prev = next;
                from = to;
            }
            core::mem::swap(&mut polygon, &mut output);
        }

        polygon.retain(|v| v.position.w > 0.0);
        for i in 2..polygon.len() {
            rasterizer::triangle(target, [polygon[0], polygon[i - 1], polygon[i]].map(project), state);
        }
    }
}
