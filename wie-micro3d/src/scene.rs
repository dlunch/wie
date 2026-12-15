use alloc::{
    collections::{BTreeMap, btree_map::Entry},
    vec::Vec,
};
use core::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Vec2, Vec3};

use wie_backend::render::{
    fragment::{BlendFactor, Cull, FragmentState},
    rasterizer::{self, ScreenVertex},
    target::Target,
    texture::Texture,
};
use wie_util::Result;

use crate::{
    fixed::{Affine, Angle, Fixed, FixedVector},
    primitive::{BLEND_ADD, BLEND_HALF, BLEND_NORMAL, Command},
};

// Render attribute bits (MascotCapsule v3 Effect3D ENV_ATTR_LIGHTING and ENV_ATTR_SEMI_TRANSPARENT).
pub const ATTRIBUTE_LIGHTING: i32 = 1;
pub const ATTRIBUTE_BLEND: i32 = 8;

// A quad clipped by both the near and the far plane.
const MAX_VERTICES: usize = 6;

pub enum Projection {
    /// `angle` is the full horizontal field of view; y uses the same scale.
    Perspective { near: i32, far: i32, angle: Angle },
    /// `width` x `height` view units cover the target.
    Orthographic { width: i32, height: i32 },
}

pub struct Layout {
    pub view: Affine,
    pub projection: Projection,
    pub center: (i32, i32),
    pub target_size: (u32, u32),
}

pub struct Effect {
    pub attribute: i32,
    pub ambient: Fixed,
    /// The light's travel direction negated, scaled by its intensity, in view space.
    pub light: FixedVector,
}

pub struct Primitives<'a> {
    pub command: Command,
    pub coords: &'a [IVec3],
    pub normals: &'a [FixedVector],
    /// Texel coordinates, origin at the top-left texel.
    pub texture_coords: &'a [[i32; 2]],
    /// 0x00RRGGBB.
    pub colors: &'a [u32],
    /// Caller's handle of the bound texture, 0 if none.
    pub texture: u32,
}

#[derive(Clone, Copy)]
struct ViewVertex {
    position: Vec3,
    texture_coord: Vec2,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct PolygonVertex {
    x: f32,
    y: f32,
    inv_w: f32,
    u: f32,
    v: f32,
}

/// A projected, lit line or polygon waiting for `flush`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Polygon {
    depth: f32,
    texture: u32,
    blend: u32,
    color_key: u32,
    color: [f32; 3],
    vertex_count: u32,
    vertices: [PolygonVertex; MAX_VERTICES],
}

/// Transforms, clips, projects and lights the primitives now, so later changes to the layout or effect do not
/// affect them.
pub fn submit_primitives(layout: &Layout, effect: &Effect, primitives: &Primitives, out: &mut Vec<Polygon>) {
    let command = &primitives.command;
    // Lines are never lit (MascotCapsule v3 programming manual §4.4.2).
    let lit = command.lighting && command.normals && command.vertices > 2 && effect.attribute & ATTRIBUTE_LIGHTING != 0;
    // Blend modes apply only while semi-transparency is enabled (programming manual §4.6.3).
    let blend = if effect.attribute & ATTRIBUTE_BLEND != 0 {
        command.blend
    } else {
        BLEND_NORMAL
    };
    let fractions = |vector: [Fixed; 3]| Vec3::from_array(vector.map(|fraction| fraction.to_f64() as f32));
    let rotation = layout.view.rows.map(|row| fractions(row.rotation));
    let light = fractions([effect.light.x, effect.light.y, effect.light.z]);

    for index in 0..command.count {
        let mut vertices: Vec<ViewVertex> = (index * command.vertices..(index + 1) * command.vertices)
            .map(|vertex| {
                let position = layout.view.transform(primitives.coords[vertex]);
                let texture_coord = if command.texture_coords {
                    let [u, v] = primitives.texture_coords[vertex];
                    Vec2::new(u as f32, v as f32)
                } else {
                    Vec2::ZERO
                };
                ViewVertex {
                    position: Vec3::new(position.x as f32, position.y as f32, position.z as f32),
                    texture_coord,
                }
            })
            .collect();
        let depth = vertices.iter().map(|vertex| vertex.position.z).sum::<f32>() / vertices.len() as f32;

        let mut color = if command.colors {
            let rgb = primitives.colors[index];
            Vec3::new((rgb >> 16 & 0xff) as f32, (rgb >> 8 & 0xff) as f32, (rgb & 0xff) as f32) / 255.0
        } else {
            Vec3::ONE
        };
        if lit {
            let normal = primitives.normals[index];
            let normal = fractions([normal.x, normal.y, normal.z]);
            let normal = Vec3::new(rotation[0].dot(normal), rotation[1].dot(normal), rotation[2].dot(normal)).normalize_or_zero();
            // The lit colour saturates before texturing, as in fixed-function OpenGL lighting.
            let shade = effect.ambient.to_f64() as f32 + normal.dot(light).max(0.0);
            color = (color * shade).min(Vec3::ONE);
        }

        let (width, height) = (layout.target_size.0 as f32, layout.target_size.1 as f32);
        let (center_x, center_y) = (layout.center.0 as f32, layout.center.1 as f32);
        let projected: Vec<PolygonVertex> = match layout.projection {
            Projection::Perspective { near, far, angle } => {
                let closed = command.vertices > 2;
                vertices = clip(vertices, closed, near as f32, |z| z >= near as f32);
                vertices = clip(vertices, closed, far as f32, |z| z <= far as f32);
                let scale = width / 2.0 / libm::tan(angle.radians() / 2.0) as f32;
                vertices
                    .iter()
                    .map(|vertex| PolygonVertex {
                        x: center_x + scale * vertex.position.x / vertex.position.z,
                        y: center_y + scale * vertex.position.y / vertex.position.z,
                        inv_w: 1.0 / vertex.position.z,
                        u: vertex.texture_coord.x,
                        v: vertex.texture_coord.y,
                    })
                    .collect()
            }
            Projection::Orthographic {
                width: view_width,
                height: view_height,
            } => vertices
                .iter()
                .map(|vertex| PolygonVertex {
                    x: center_x + vertex.position.x * width / view_width as f32,
                    y: center_y + vertex.position.y * height / view_height as f32,
                    inv_w: 1.0,
                    u: vertex.texture_coord.x,
                    v: vertex.texture_coord.y,
                })
                .collect(),
        };
        if projected.len() < command.vertices.min(3) {
            continue;
        }

        let mut polygon = Polygon {
            depth,
            texture: if command.texture_coords { primitives.texture } else { 0 },
            blend,
            color_key: command.color_key as u32,
            color: color.to_array(),
            vertex_count: projected.len() as u32,
            ..Zeroable::zeroed()
        };
        polygon.vertices[..projected.len()].copy_from_slice(&projected);
        out.push(polygon);
    }
}

/// Clips a polygon, or a line if not `closed`, against the plane z = `plane`, keeping the side where `keep`
/// holds (Sutherland-Hodgman).
fn clip(vertices: Vec<ViewVertex>, closed: bool, plane: f32, keep: impl Fn(f32) -> bool) -> Vec<ViewVertex> {
    let (Some(&first), Some(&last)) = (vertices.first(), vertices.last()) else {
        return vertices;
    };
    let mut previous = if closed { last } else { first };
    let mut out = Vec::with_capacity(vertices.len() + 1);
    if !closed && keep(previous.position.z) {
        out.push(previous);
    }
    for &current in &vertices[!closed as usize..] {
        let inside = keep(current.position.z);
        if keep(previous.position.z) != inside {
            let t = (plane - previous.position.z) / (current.position.z - previous.position.z);
            out.push(ViewVertex {
                position: previous.position.lerp(current.position, t),
                texture_coord: previous.texture_coord.lerp(current.texture_coord, t),
            });
        }
        if inside {
            out.push(current);
        }
        previous = current;
    }
    out
}

/// Screen rows that `flush` may write.
pub fn touched_rows(polygons: &[Polygon]) -> Range<i32> {
    let ys = polygons
        .iter()
        .flat_map(|polygon| polygon.vertices[..polygon.vertex_count as usize].iter().map(|vertex| vertex.y));
    let (top, bottom) = ys.fold((f32::MAX, f32::MIN), |(top, bottom), y| (top.min(y), bottom.max(y)));
    libm::floorf(top) as i32..libm::ceilf(bottom) as i32 + 1
}

/// Draws the polygons far to near without a depth buffer (painter's algorithm, MascotCapsule v3 programming
/// manual §4.2.4). The target's row 0 is screen row `top`; `texture` resolves the handles given at submission.
pub fn flush(polygons: &mut [Polygon], target: &mut Target, top: i32, mut texture: impl FnMut(u32) -> Result<Option<Texture>>) -> Result<()> {
    polygons.sort_by(|a, b| b.depth.total_cmp(&a.depth));

    let mut states = BTreeMap::new();
    for polygon in polygons.iter() {
        let state = match states.entry(polygon.texture) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(FragmentState {
                cull: Cull::None,
                textures: [if polygon.texture == 0 { None } else { texture(polygon.texture)? }, None],
                depth_test: false,
                depth_write: false,
                ..Default::default()
            }),
        };
        state.blend = match polygon.blend {
            BLEND_HALF => (BlendFactor::Constant(0.5), BlendFactor::Constant(0.5)),
            BLEND_ADD => (BlendFactor::One, BlendFactor::One),
            _ => (BlendFactor::One, BlendFactor::Zero),
        };
        // The colour key drops texels with alpha 0, palette index 0.
        state.alpha_threshold = if polygon.color_key != 0 { 0.5 } else { 0.0 };

        let (texture_width, texture_height) = state.textures[0]
            .as_ref()
            .map_or((1.0, 1.0), |texture| (texture.width as f32, texture.height as f32));
        let color = Vec3::from_array(polygon.color).extend(1.0);
        let vertices: Vec<ScreenVertex> = polygon.vertices[..polygon.vertex_count as usize]
            .iter()
            .map(|vertex| ScreenVertex {
                position: Vec3::new(vertex.x, vertex.y - top as f32, 0.0),
                inv_w: vertex.inv_w,
                colors: [color; 2],
                eye_z: 0.0,
                // Texture coordinates address texel centres.
                tex_coords: [
                    Vec3::new((vertex.u + 0.5) / texture_width, (vertex.v + 0.5) / texture_height, 1.0),
                    Vec3::ZERO,
                ],
            })
            .collect();
        if let [start, end] = vertices[..] {
            rasterizer::line(target, [start, end], state);
        } else {
            for index in 1..vertices.len() - 1 {
                rasterizer::triangle(target, [vertices[0], vertices[index], vertices[index + 1]], state);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use glam::DAffine3;

    use super::*;

    #[test]
    fn submit_drops_polygons_before_the_near_plane_and_clips_crossing_ones() {
        let layout = Layout {
            view: DAffine3::IDENTITY.into(),
            projection: Projection::Perspective {
                near: 10,
                far: 1000,
                angle: Angle(1024),
            },
            center: (0, 0),
            target_size: (240, 320),
        };
        let effect = Effect {
            attribute: 0,
            ambient: Fixed::ONE,
            light: Zeroable::zeroed(),
        };
        let coords = [
            IVec3::new(0, 0, 5),
            IVec3::new(10, 0, 5),
            IVec3::new(0, 10, 5),
            IVec3::new(0, 0, 5),
            IVec3::new(10, 0, 20),
            IVec3::new(0, 10, 20),
        ];
        let primitives = Primitives {
            command: Command::decode(0x0302_0000).unwrap(),
            coords: &coords,
            normals: &[],
            texture_coords: &[],
            colors: &[],
            texture: 0,
        };

        let mut polygons = Vec::new();
        submit_primitives(&layout, &effect, &primitives, &mut polygons);
        assert_eq!(polygons.iter().map(|polygon| polygon.vertex_count).collect::<Vec<_>>(), [4]);
    }
}
