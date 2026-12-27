use alloc::vec::Vec;

use glam::{Mat4, Vec2, Vec3, Vec4};

use wie_backend::render::{
    fragment::FragmentState,
    texture::{TEXTURE_UNITS, Texture},
    vertex::Vertex,
};

/// Consecutive runs of vertex indices, each of which forms a strip of triangles.
pub struct TriangleStrips {
    pub indices: Vec<i32>,
    pub lengths: Vec<i32>,
}

impl TriangleStrips {
    pub fn triangles(&self) -> Vec<[usize; 3]> {
        let mut triangles = Vec::new();
        let mut offset = 0;
        for &length in &self.lengths {
            let end = offset + length as usize;
            for (i, window) in self.indices[offset..end].windows(3).enumerate() {
                let mut triangle = [window[0] as usize, window[1] as usize, window[2] as usize];
                if i % 2 == 1 {
                    triangle.swap(0, 1);
                }
                triangles.push(triangle);
            }
            offset = end;
        }
        triangles
    }
}

pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

pub struct ViewPick {
    pub point: Vec2,
    pub view: Mat4,
    pub projection: Mat4,
    pub unproject: Mat4,
}

pub struct Hit {
    pub distance: f32,
    pub normal: Vec3,
    pub tex_coords: [Vec2; TEXTURE_UNITS],
    pub submesh: usize,
}

impl Ray {
    pub fn intersect(
        &self,
        model: Mat4,
        vertices: &[Vertex],
        triangles: &[[usize; 3]],
        state: &FragmentState,
        submesh: usize,
        mut limit: f32,
    ) -> Option<Hit> {
        // Test in the group's coordinates so reflections reverse the facing seen by the ray.
        let points: Vec<_> = vertices
            .iter()
            .map(|v| {
                let point = model * v.position;
                point.truncate() / point.w
            })
            .collect();
        let mut closest = None;
        for &[i, j, k] in triangles {
            let a = points[i];
            let ab = points[j] - a;
            let ac = points[k] - a;
            let normal = ab.cross(ac);
            let denom = self.direction.dot(normal);
            let back_facing = (denom > 0.0) != state.clockwise;
            if denom == 0.0 || state.cull.rejects(back_facing) {
                continue;
            }
            let distance = (a - self.origin).dot(normal) / denom;
            if !(0.0..limit).contains(&distance) {
                continue;
            }
            // The two edge distances give barycentric weights without normalizing the ray.
            let cross = (self.origin - a).cross(self.direction);
            let u = -cross.dot(ac) / denom;
            let v = cross.dot(ab) / denom;
            if u < 0.0 || v < 0.0 || u + v > 1.0 {
                continue;
            }
            limit = distance;
            closest = Some((i, j, k, u, v));
        }
        let (i, j, k, u, v) = closest?;
        let interpolate = |a: Vec3, b: Vec3, c: Vec3| a * (1.0 - u - v) + b * u + c * v;
        let normal = interpolate(vertices[i].normal, vertices[j].normal, vertices[k].normal).normalize_or(Vec3::Z);
        let tex_coords = core::array::from_fn(|unit| {
            let uv = interpolate(vertices[i].tex_coords[unit], vertices[j].tex_coords[unit], vertices[k].tex_coords[unit]);
            uv.truncate() / uv.z
        });
        Some(Hit {
            distance: limit,
            normal,
            tex_coords,
            submesh,
        })
    }
}

pub struct SpriteQuad {
    top_left: Vec2,
    bottom_right: Vec2,
    uv_start: Vec2,
    uv_end: Vec2,
    pub depth: f32,
    pub eye_z: f32,
}

impl SpriteQuad {
    pub fn project(
        model_view: Mat4,
        projection: Mat4,
        unscaled_viewport: Option<Vec2>,
        crop_origin: Vec2,
        crop_size: Vec2,
        image_size: Vec2,
    ) -> Option<Self> {
        let origin = model_view.w_axis;
        let clip = projection * origin;
        if clip.w <= 0.0 || crop_size.x == 0.0 || crop_size.y == 0.0 {
            return None;
        }
        let center = clip.truncate() / clip.w;
        let size = if let Some(viewport) = unscaled_viewport {
            crop_size.abs() * 2.0 / viewport
        } else {
            // Measure the axes in eye space, then project the same lengths along the camera axes.
            let length = |axis: Vec4| {
                let point = model_view * axis + origin;
                let distance = (point.truncate() / point.w).distance(origin.truncate() / origin.w);
                let shifted = projection * (origin + axis * distance);
                center.distance(shifted.truncate() / shifted.w)
            };
            Vec2::new(length(Vec4::X), length(Vec4::Y))
        };
        let low = crop_origin.max(Vec2::ZERO);
        let high = (crop_origin + crop_size.abs()).min(image_size);
        if !high.cmpgt(low).all() || !size.cmpgt(Vec2::ZERO).all() {
            return None;
        }
        // Clip the source window before projecting its edges. Negative crop sizes reverse only the UVs.
        let flip = crop_size.cmplt(Vec2::ZERO);
        let start = Vec2::select(flip, high, low);
        let end = Vec2::select(flip, low, high);
        let middle = crop_origin + crop_size.abs() * 0.5;
        let scale = Vec2::new(size.x, -size.y) / crop_size;
        Some(Self {
            top_left: center.truncate() + (start - middle) * scale,
            bottom_right: center.truncate() + (end - middle) * scale,
            uv_start: start / image_size,
            uv_end: end / image_size,
            depth: center.z,
            eye_z: origin.z / origin.w,
        })
    }

    pub fn vertices(&self, alpha: f32) -> Vec<Vertex> {
        [Vec2::ZERO, Vec2::Y, Vec2::X, Vec2::ONE]
            .into_iter()
            .map(|corner| {
                let point = self.top_left + (self.bottom_right - self.top_left) * corner;
                let uv = self.uv_start + (self.uv_end - self.uv_start) * corner;
                let mut tex_coords = [Vec3::Z; TEXTURE_UNITS];
                tex_coords[0] = uv.extend(1.0);
                Vertex {
                    position: point.extend(self.eye_z).extend(1.0),
                    color: Vec3::ONE.extend(alpha),
                    normal: Vec3::Z,
                    tex_coords,
                }
            })
            .collect()
    }

    pub fn pick(&self, ray: &Ray, view: &ViewPick, texture: &Texture, threshold: f32) -> Option<Hit> {
        let relative = (view.point - self.top_left) / (self.bottom_right - self.top_left);
        if !relative.cmpge(Vec2::ZERO).all() || !relative.cmplt(Vec2::ONE).all() {
            return None;
        }
        let uv = self.uv_start + (self.uv_end - self.uv_start) * relative;
        let x = ((uv.x * texture.width as f32) as usize).min(texture.width - 1);
        let y = ((uv.y * texture.height as f32) as usize).min(texture.height - 1);
        if (texture.pixels[y * texture.width + x].a as f32) / 255.0 < threshold {
            return None;
        }
        let position = view.unproject.project_point3(view.point.extend(self.depth));
        let distance = (position - ray.origin).dot(ray.direction) / ray.direction.length_squared();
        let mut tex_coords = [Vec2::ZERO; TEXTURE_UNITS];
        tex_coords[0] = uv;
        Some(Hit {
            distance,
            normal: Vec3::Z,
            tex_coords,
            submesh: 0,
        })
    }
}
