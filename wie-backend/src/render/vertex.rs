use alloc::vec::Vec;
use core::array;

use glam::{Mat3, Mat4, Vec3, Vec4};

use super::{
    Target,
    rasterizer::{FragmentState, ScreenVertex, TEXTURE_UNITS},
};

pub struct Vertex {
    pub position: Vec4,
    pub color: Vec4,
    pub normal: Vec3,
    /// The s, t and q components of each transformed texture coordinate.
    pub tex_coords: [Vec3; TEXTURE_UNITS],
}

#[derive(Clone, Copy)]
pub enum LightSource {
    Ambient,
    Directional { toward_light: Vec3 },
    Point { position: Vec3, attenuation: Vec3, spot: Option<Spot> },
}

#[derive(Clone, Copy)]
pub struct Spot {
    pub direction: Vec3,
    pub cutoff_cos: f32,
    pub exponent: f32,
}

#[derive(Clone, Copy)]
pub struct Light {
    pub source: LightSource,
    pub intensity: Vec3,
}

pub struct Material {
    pub ambient: Vec3,
    pub diffuse: Vec4,
    pub emissive: Vec3,
    pub specular: Vec3,
    pub shininess: f32,
    pub track_color: bool,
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

impl Material {
    fn shade(&self, state: &VertexState, position: Vec3, normal: Vec3, color: Vec4) -> Vec4 {
        let (ambient, diffuse) = if self.track_color {
            (color.truncate(), color)
        } else {
            (self.ambient, self.diffuse)
        };
        let viewer = if state.local_viewer { (-position).normalize_or_zero() } else { Vec3::Z };
        let mut result = self.emissive;
        for light in &state.lights {
            let mut intensity = light.intensity;
            let direction = match light.source {
                LightSource::Ambient => {
                    result += intensity * ambient;
                    continue;
                }
                LightSource::Directional { toward_light } => toward_light,
                LightSource::Point {
                    position: origin,
                    attenuation,
                    spot,
                } => {
                    let delta = origin - position;
                    let d = delta.length();
                    let direction = delta.normalize_or_zero();
                    if let Some(spot) = spot {
                        let cos = spot.direction.dot(-direction);
                        if cos < spot.cutoff_cos {
                            continue;
                        }
                        intensity *= libm::powf(cos.min(1.0), spot.exponent);
                    }
                    intensity /= attenuation.dot(Vec3::new(1.0, d, d * d));
                    direction
                }
            };
            let cosine = normal.dot(direction);
            if cosine > 0.0 {
                let halfway = (direction + viewer).normalize_or_zero();
                let specular = libm::powf(normal.dot(halfway).clamp(0.0, 1.0), self.shininess);
                result += intensity * (cosine * diffuse.truncate() + specular * self.specular);
            }
        }
        result.clamp(Vec3::ZERO, Vec3::ONE).extend(diffuse.w)
    }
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
    let normals = state.material.as_ref().map(|_| Mat3::from_mat4(state.model_view).inverse().transpose());
    let vertices: Vec<_> = vertices
        .iter()
        .map(|vertex| {
            let eye = state.model_view * vertex.position;
            let mut colors = [vertex.color; 2];
            if let (Some(material), Some(matrix)) = (&state.material, normals) {
                let normal = (matrix * vertex.normal).normalize_or_zero();
                colors[0] = material.shade(state, eye.truncate(), normal, vertex.color);
                colors[1] = if state.two_sided {
                    material.shade(state, eye.truncate(), -normal, vertex.color)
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
    let mut output = Vec::new();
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
            target.triangle([polygon[0], polygon[i - 1], polygon[i]].map(project), fragments);
        }
    }
}
