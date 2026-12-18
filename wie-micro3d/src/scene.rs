use alloc::{
    collections::{BTreeMap, btree_map::Entry},
    vec::Vec,
};
use core::{iter, num::NonZeroU32};

use bitflags::bitflags;
use bytemuck::{Pod, Zeroable, cast_slice};
use glam::{DAffine3, DVec3, IVec2, IVec3, Vec2, Vec3, Vec4};

use wie_backend::{
    canvas::{PixelType, Rgb8Pixel},
    render::{
        fragment::{BlendFactor, Cull, FragmentState},
        rasterizer::{self, ScreenVertex},
        target::Target,
        texture::Texture,
    },
};
use wie_util::Result;

use crate::{
    fixed::{Angle, Fixed, FixedVector},
    mbac::{Material, Model, Paint},
    primitive::{Blend, Command, PrimitiveAttribute},
};

bitflags! {
    /// The Render attribute word (MascotCapsule v3 Effect3D ENV_ATTR_*).
    #[derive(Clone, Copy, Pod, Zeroable)]
    #[repr(transparent)]
    pub struct EnvironmentAttribute: i32 {
        const LIGHTING = 1;
        const SEMI_TRANSPARENT = 8;
    }
}

// A quad clipped by both the near and the far plane.
const MAX_VERTICES: usize = 6;

/// Each projection draws only what lies between the planes z = `near` and z = `far` in view space. Widths and heights
/// are positive.
pub enum Projection {
    /// `angle` is the full horizontal field of view; y uses the same scale.
    Perspective { near: i32, far: i32, angle: Angle },
    /// `width` x `height` view units at the near plane cover the target.
    PerspectiveSize { near: i32, far: i32, width: Fixed, height: Fixed },
    /// `width` x `height` view units cover the target.
    Orthographic { near: i32, far: i32, width: i32, height: i32 },
    /// A view unit spans `x` pixels horizontally and `y` pixels vertically.
    OrthographicScale { near: i32, far: i32, x: Fixed, y: Fixed },
}

pub struct Layout {
    pub view: DAffine3,
    pub projection: Projection,
    pub center: IVec2,
    pub target_size: IVec2,
}

pub struct Effect {
    pub attribute: EnvironmentAttribute,
    pub ambient: Fixed,
    /// The light's travel direction negated, scaled by its intensity, in view space.
    pub light: FixedVector,
}

impl Effect {
    /// The `light` vector of a light travelling along `direction`, of any length, with `intensity`.
    pub fn light_vector(direction: IVec3, intensity: Fixed) -> FixedVector {
        (direction.as_dvec3().normalize_or(DVec3::Z) * -intensity.to_f64()).into()
    }
}

/// A caller-chosen identifier of a texture, which `flush` hands back to be resolved.
#[derive(Clone, Copy)]
pub struct TextureHandle(NonZeroU32);

impl TextureHandle {
    /// None for 0.
    pub fn new(value: u32) -> Option<Self> {
        NonZeroU32::new(value).map(Self)
    }

    pub fn get(self) -> u32 {
        self.0.get()
    }
}

pub struct Primitives<'a> {
    command: Command,
    coords: &'a [IVec3],
    normals: &'a [FixedVector],
    /// Texel coordinates, origin at the top-left texel.
    texture_coords: &'a [IVec2],
    colors: &'a [<Rgb8Pixel as PixelType>::DataType],
    texture: Option<TextureHandle>,
}

impl<'a> Primitives<'a> {
    /// `arrays` are the coordinate, normal, texture coordinate and colour arrays with the lengths of
    /// `command.array_lengths()`.
    pub fn new(command: Command, arrays: &'a [Vec<i32>; 4], texture: Option<TextureHandle>) -> Self {
        let [coords, normals, texture_coords, colors] = arrays;
        Self {
            command,
            coords: cast_slice(coords),
            normals: cast_slice(normals),
            texture_coords: cast_slice(texture_coords),
            colors: cast_slice(colors),
            texture,
        }
    }
}

pub struct Figure<'a> {
    pub model: &'a Model,
    /// Each bone's transform into model space.
    pub posture: &'a [DAffine3],
    pub texture: Option<TextureHandle>,
}

#[derive(Clone, Copy)]
struct ViewVertex {
    position: Vec3,
    texture_coord: Vec2,
    /// The lighting factor the colour is multiplied by; 1 when unlit.
    shade: f32,
}

/// A line or polygon in view space with its paint, before clipping and projection.
struct Shape {
    vertices: Vec<ViewVertex>,
    color: Vec3,
    texture: Option<TextureHandle>,
    attribute: PrimitiveAttribute,
    /// Drops the polygon when its back faces the viewer.
    cull_back: bool,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct PolygonVertex {
    position: Vec2,
    inv_w: f32,
    texture_coord: Vec2,
    shade: f32,
}

/// A projected, lit line or polygon waiting for `flush`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Polygon {
    depth: f32,
    texture: Option<NonZeroU32>,
    attribute: PrimitiveAttribute,
    color: Vec3,
    vertex_count: u32,
    vertices: [PolygonVertex; MAX_VERTICES],
}

/// Transforms, clips, projects and lights the primitives now, so later changes to the layout or effect do not
/// affect them.
pub fn submit_primitives(layout: &Layout, effect: &Effect, primitives: &Primitives, out: &mut Vec<Polygon>) {
    let command = &primitives.command;
    // Lines are never lit (MascotCapsule v3 programming manual §4.4.2).
    let lit = command.attribute.contains(PrimitiveAttribute::LIGHTING)
        && command.has_normals
        && command.vertex_count > 2
        && effect.attribute.contains(EnvironmentAttribute::LIGHTING);
    let light = DVec3::from(effect.light).as_vec3();

    for index in 0..command.count {
        let shade = if lit {
            shade(effect.ambient, light, &layout.view, DVec3::from(primitives.normals[index]))
        } else {
            1.0
        };
        let vertices = (index * command.vertex_count..(index + 1) * command.vertex_count)
            .map(|vertex| {
                let position = layout.view.transform_point3(primitives.coords[vertex].as_dvec3()).as_vec3();
                let texture_coord = if command.has_texture_coords {
                    primitives.texture_coords[vertex].as_vec2()
                } else {
                    Vec2::ZERO
                };
                ViewVertex {
                    position,
                    texture_coord,
                    shade,
                }
            })
            .collect();
        let shape = Shape {
            vertices,
            color: if command.has_colors {
                Vec4::from(Rgb8Pixel::to_color(primitives.colors[index])).truncate()
            } else {
                Vec3::ONE
            },
            texture: if command.has_texture_coords { primitives.texture } else { None },
            attribute: command.attribute,
            cull_back: false,
        };
        queue(layout, effect, shape, out);
    }
}

/// Transforms each vertex by its bone's posture, lights it, and queues the faces like `submit_primitives`.
pub fn submit_figure(layout: &Layout, effect: &Effect, figure: &Figure, out: &mut Vec<Polygon>) {
    let model = figure.model;
    // Bones own consecutive runs of vertices; vertices after the last run stay in model space.
    let mut transforms = Vec::with_capacity(model.vertices.len());
    for (bone, posture) in model.bones.iter().zip(figure.posture) {
        transforms.extend(iter::repeat_n(layout.view * *posture, bone.vertex_count));
    }
    transforms.resize(model.vertices.len(), layout.view);

    let normals = model
        .normals
        .as_ref()
        .filter(|_| effect.attribute.contains(EnvironmentAttribute::LIGHTING));
    let light = DVec3::from(effect.light).as_vec3();
    let view_vertices: Vec<(Vec3, f32)> = model
        .vertices
        .iter()
        .zip(&transforms)
        .enumerate()
        .map(|(index, (&vertex, transform))| {
            let position = transform.transform_point3(vertex.as_dvec3()).as_vec3();
            (
                position,
                normals.map_or(1.0, |normals| shade(effect.ambient, light, transform, normals[index])),
            )
        })
        .collect();

    for face in &model.faces {
        let (color, texture, texture_coords) = match face.paint {
            Paint::Color(color) => (Vec4::from(color).truncate(), None, [IVec2::ZERO; 4]),
            Paint::Texture(texture_coords) => (Vec3::ONE, figure.texture, texture_coords),
        };
        let vertices = face.vertices[..face.vertex_count]
            .iter()
            .zip(texture_coords)
            .map(|(&index, texture_coord)| {
                let (position, shade) = view_vertices[index];
                ViewVertex {
                    position,
                    texture_coord: texture_coord.as_vec2(),
                    shade: if face.material.contains(Material::LIGHTING) { shade } else { 1.0 },
                }
            })
            .collect();
        let shape = Shape {
            vertices,
            color,
            texture,
            // Subtractive blending is drawn as normal blending.
            attribute: PrimitiveAttribute::new(
                face.material.contains(Material::TRANSPARENT),
                face.material.blend().unwrap_or(Blend::Normal),
            ),
            cull_back: !face.material.contains(Material::DOUBLE_SIDED),
        };
        queue(layout, effect, shape, out);
    }
}

/// The diffuse lighting factor: `ambient` plus the cosine between the `light` vector and the normal turned into
/// view space by `transform`.
fn shade(ambient: Fixed, light: Vec3, transform: &DAffine3, normal: DVec3) -> f32 {
    let normal = (transform.matrix3 * normal).as_vec3().normalize_or_zero();
    ambient.to_f64() as f32 + normal.dot(light).max(0.0)
}

/// Clips and projects a shape, drops it if it faces away, and queues what is left.
fn queue(layout: &Layout, effect: &Effect, shape: Shape, out: &mut Vec<Polygon>) {
    let Shape {
        mut vertices,
        color,
        texture,
        attribute,
        cull_back,
    } = shape;
    let depth = vertices.iter().map(|vertex| vertex.position.z).sum::<f32>() / vertices.len() as f32;
    let closed = vertices.len() > 2;

    let size = layout.target_size.as_vec2();
    let center = layout.center.as_vec2();
    // `scale` is pixels per view unit, at z = 1 for a perspective projection.
    let (near, far, scale, perspective) = match layout.projection {
        Projection::Perspective { near, far, angle } => (near, far, Vec2::splat(size.x / 2.0 / libm::tan(angle.radians() / 2.0) as f32), true),
        Projection::PerspectiveSize { near, far, width, height } => (
            near,
            far,
            size * near as f32 / Vec2::new(width.to_f64() as f32, height.to_f64() as f32),
            true,
        ),
        Projection::Orthographic { near, far, width, height } => (near, far, size / Vec2::new(width as f32, height as f32), false),
        Projection::OrthographicScale { near, far, x, y } => (near, far, Vec2::new(x.to_f64() as f32, y.to_f64() as f32), false),
    };
    vertices = clip(vertices, closed, near as f32, |z| z >= near as f32);
    vertices = clip(vertices, closed, far as f32, |z| z <= far as f32);
    let projected: Vec<PolygonVertex> = vertices
        .iter()
        .map(|vertex| {
            let w = if perspective { vertex.position.z } else { 1.0 };
            PolygonVertex {
                position: center + scale * vertex.position.truncate() / w,
                inv_w: 1.0 / w,
                texture_coord: vertex.texture_coord,
                shade: vertex.shade,
            }
        })
        .collect();
    if projected.len() < if closed { 3 } else { 2 } {
        return;
    }
    if cull_back {
        // Front faces wind clockwise on screen (programming guide 2.4); with y down that is a positive area.
        let area: f32 = projected
            .iter()
            .zip(projected.iter().cycle().skip(1))
            .map(|(a, b)| a.position.perp_dot(b.position))
            .sum();
        if area < 0.0 {
            return;
        }
    }

    let mut polygon = Polygon {
        depth,
        texture: texture.map(|handle| handle.0),
        // Blend modes apply only while semi-transparency is enabled (programming manual §4.6.3).
        attribute: if effect.attribute.contains(EnvironmentAttribute::SEMI_TRANSPARENT) {
            attribute
        } else {
            attribute - PrimitiveAttribute::BLEND
        },
        color,
        vertex_count: projected.len() as u32,
        ..Zeroable::zeroed()
    };
    polygon.vertices[..projected.len()].copy_from_slice(&projected);
    out.push(polygon);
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
                shade: previous.shade + (current.shade - previous.shade) * t,
            });
        }
        if inside {
            out.push(current);
        }
        previous = current;
    }
    out
}

/// Draws the polygons far to near without a depth buffer (painter's algorithm, MascotCapsule v3 programming
/// manual §4.2.4); `texture` resolves the handles given at submission and is called at most once per distinct
/// handle.
pub fn flush(polygons: &mut [Polygon], target: &mut Target, mut texture: impl FnMut(TextureHandle) -> Result<Option<Texture>>) -> Result<()> {
    polygons.sort_by(|a, b| b.depth.total_cmp(&a.depth));

    let mut states = BTreeMap::new();
    for polygon in polygons.iter() {
        let state = match states.entry(polygon.texture) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(FragmentState {
                cull: Cull::None,
                textures: [
                    match polygon.texture {
                        Some(handle) => texture(TextureHandle(handle))?,
                        None => None,
                    },
                    None,
                ],
                depth_test: false,
                depth_write: false,
                ..Default::default()
            }),
        };
        state.blend = match polygon.attribute.blend() {
            Some(Blend::Normal) | None => (BlendFactor::One, BlendFactor::Zero),
            Some(Blend::Half) => (BlendFactor::Constant(0.5), BlendFactor::Constant(0.5)),
            Some(Blend::Add) => (BlendFactor::One, BlendFactor::One),
        };
        // The colour key drops texels with alpha 0, palette index 0.
        state.alpha_threshold = if polygon.attribute.contains(PrimitiveAttribute::COLOR_KEY) {
            0.5
        } else {
            0.0
        };

        let texture_size = state.textures[0]
            .as_ref()
            .map_or(Vec2::ONE, |texture| Vec2::new(texture.width as f32, texture.height as f32));
        let vertices: Vec<ScreenVertex> = polygon.vertices[..polygon.vertex_count as usize]
            .iter()
            .map(|vertex| ScreenVertex {
                position: vertex.position.extend(0.0),
                inv_w: vertex.inv_w,
                // The lit colour saturates before texturing, as in fixed-function OpenGL lighting.
                colors: [(polygon.color * vertex.shade).min(Vec3::ONE).extend(1.0); 2],
                eye_z: 0.0,
                // Texture coordinates address texel centres.
                tex_coords: [((vertex.texture_coord + 0.5) / texture_size).extend(1.0), Vec3::ZERO],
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
    use alloc::{vec, vec::Vec};

    use wie_backend::canvas::{ArgbPixel, Canvas, Clip, ImageBufferCanvas, VecImageBuffer};

    use super::*;
    use crate::mbac::Face;

    #[test]
    fn flush_draws_nearer_polygons_over_farther_ones() {
        let layout = Layout {
            view: DAffine3::IDENTITY,
            projection: Projection::Orthographic {
                near: 0,
                far: 100,
                width: 4,
                height: 4,
            },
            center: IVec2::ZERO,
            target_size: IVec2::new(4, 4),
        };
        let effect = Effect {
            attribute: EnvironmentAttribute::empty(),
            ambient: Fixed::ONE,
            light: Zeroable::zeroed(),
        };
        // The nearer red quad covers pixels 0-1 and is submitted first; the farther green one covers pixels 1-2.
        let quad = |offset: i32, z: i32| {
            [(0, 0), (2, 0), (2, 2), (0, 2)].map(|(x, y)| IVec3 {
                x: x + offset,
                y: y + offset,
                z,
            })
        };
        let coords = [quad(0, 1), quad(1, 10)].concat();
        let primitives = Primitives {
            command: Command::decode(0x0402_0800).unwrap(),
            coords: &coords,
            normals: &[],
            texture_coords: &[],
            colors: &[0xff0000, 0x00ff00],
            texture: None,
        };
        let mut polygons = Vec::new();
        submit_primitives(&layout, &effect, &primitives, &mut polygons);

        let background = 0xff0000ff;
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::from_raw(4, 4, vec![background; 16]));
        let clip = Clip {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        flush(&mut polygons, &mut Target::new(&mut canvas, None, false, clip, clip), |_| Ok(None)).unwrap();

        let pixel = |x, y| ArgbPixel::from_color(canvas.image().get_pixel(x, y));
        assert_eq!([pixel(1, 1), pixel(2, 2), pixel(3, 3)], [0xffff0000, 0xff00ff00, background]);
    }

    #[test]
    fn submit_drops_polygons_before_the_near_plane_and_clips_crossing_ones() {
        let layout = Layout {
            view: DAffine3::IDENTITY,
            projection: Projection::Perspective {
                near: 10,
                far: 1000,
                angle: Angle(1024),
            },
            center: IVec2::ZERO,
            target_size: IVec2::new(240, 320),
        };
        let effect = Effect {
            attribute: EnvironmentAttribute::empty(),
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
            texture: None,
        };

        let mut polygons = Vec::new();
        submit_primitives(&layout, &effect, &primitives, &mut polygons);
        assert_eq!(polygons.iter().map(|polygon| polygon.vertex_count).collect::<Vec<_>>(), [4]);
    }

    #[test]
    fn submit_figure_draws_models_without_normals_unlit() {
        let layout = Layout {
            view: DAffine3::IDENTITY,
            projection: Projection::Orthographic {
                near: 0,
                far: 100,
                width: 4,
                height: 4,
            },
            center: IVec2::ZERO,
            target_size: IVec2::new(4, 4),
        };
        let effect = Effect {
            attribute: EnvironmentAttribute::LIGHTING,
            ambient: Fixed(0),
            light: Zeroable::zeroed(),
        };
        let model = Model {
            vertices: vec![IVec3::new(0, 0, 1), IVec3::new(2, 0, 1), IVec3::new(0, 2, 1)],
            normals: None,
            faces: vec![Face {
                material: Material::LIGHTING,
                vertices: [0, 1, 2, 0],
                vertex_count: 3,
                paint: Paint::Texture([IVec2::ZERO; 4]),
            }],
            bones: Vec::new(),
        };
        let figure = Figure {
            model: &model,
            posture: &[],
            texture: None,
        };

        let mut polygons = Vec::new();
        submit_figure(&layout, &effect, &figure, &mut polygons);

        let [polygon] = &polygons[..] else { panic!("one polygon expected") };
        assert!(polygon.vertices[..3].iter().all(|vertex| vertex.shade == 1.0));
    }
}
