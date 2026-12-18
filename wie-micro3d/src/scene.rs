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
        fragment::{BlendEquation, BlendFactor, Cull, FragmentState},
        rasterizer::{self, ScreenVertex},
        target::Target,
        texture::{Combine, Texture, Wrap},
    },
};
use wie_util::Result;

use crate::{
    fixed::{Angle, Fixed, FixedVector},
    mbac::{Material, Paint},
    pose::PosedModel,
    primitive::{Blend, Command, Frequency, Primitive, PrimitiveAttribute, Sprite, SpriteFlags},
};

bitflags! {
    /// The Render attribute word (MascotCapsule v3 Effect3D ENV_ATTR_*).
    #[derive(Clone, Copy, Pod, Zeroable)]
    #[repr(transparent)]
    pub struct EnvironmentAttribute: i32 {
        const LIGHTING = 1;
        const SPHERE_MAP = 2;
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

/// How a projection maps view space onto a target.
struct Mapping {
    near: f32,
    far: f32,
    /// Pixels per view unit, at z = 1 for a perspective projection.
    scale: Vec2,
    /// Whether x and y are divided by z.
    perspective: bool,
}

impl Projection {
    /// The mapping onto a target of `size` pixels.
    fn mapping(&self, size: Vec2) -> Mapping {
        let (near, far, scale, perspective) = match *self {
            Self::Perspective { near, far, angle } => (near, far, Vec2::splat(size.x / 2.0 / libm::tan(angle.radians() / 2.0) as f32), true),
            Self::PerspectiveSize { near, far, width, height } => (
                near,
                far,
                size * near as f32 / Vec2::new(width.to_f64() as f32, height.to_f64() as f32),
                true,
            ),
            Self::Orthographic { near, far, width, height } => (near, far, size / Vec2::new(width as f32, height as f32), false),
            Self::OrthographicScale { near, far, x, y } => (near, far, Vec2::new(x.to_f64() as f32, y.to_f64() as f32), false),
        };
        Mapping {
            near: near as f32,
            far: far as f32,
            scale,
            perspective,
        }
    }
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
    /// The environment map added to sphere-mapped polygons while `attribute` has SPHERE_MAP.
    pub sphere_texture: Option<TextureHandle>,
}

impl Effect {
    /// The `light` vector of a light travelling along `direction`, of any length, with `intensity`.
    pub fn light_vector(direction: IVec3, intensity: Fixed) -> FixedVector {
        (direction.as_dvec3().normalize_or(DVec3::Z) * -intensity.to_f64()).into()
    }

    /// The sphere texture, if sphere mapping is on.
    fn sphere_map(&self) -> Option<TextureHandle> {
        self.sphere_texture.filter(|_| self.attribute.contains(EnvironmentAttribute::SPHERE_MAP))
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
    /// Texel coordinates, origin at the top-left texel; empty for point sprites.
    texture_coords: &'a [IVec2],
    /// Empty except for point sprites.
    sprites: &'a [Sprite],
    colors: &'a [<Rgb8Pixel as PixelType>::DataType],
    texture: Option<TextureHandle>,
}

impl<'a> Primitives<'a> {
    /// `arrays` are the coordinate, normal, texture coordinate and colour arrays with the lengths of
    /// `command.array_lengths()`.
    pub fn new(command: Command, arrays: &'a [Vec<i32>; 4], texture: Option<TextureHandle>) -> Self {
        let [coords, normals, texture_coords, colors] = arrays;
        let (texture_coords, sprites) = if command.primitive == Primitive::PointSprites {
            (&[][..], cast_slice(texture_coords))
        } else {
            (cast_slice(texture_coords), &[][..])
        };
        Self {
            command,
            coords: cast_slice(coords),
            normals: cast_slice(normals),
            texture_coords,
            sprites,
            colors: cast_slice(colors),
            texture,
        }
    }
}

#[derive(Clone, Copy)]
struct ViewVertex {
    position: Vec3,
    texture_coord: Vec2,
    /// The lighting factor the colour is multiplied by; 1 when unlit.
    shade: f32,
    /// The sphere texture coordinate, 0 to 1 across the texture.
    sphere_coord: Vec2,
}

/// A point, line or polygon in view space with its paint, before clipping and projection.
struct Shape {
    vertices: Vec<ViewVertex>,
    color: Vec3,
    texture: Option<TextureHandle>,
    sphere_texture: Option<TextureHandle>,
    attribute: PrimitiveAttribute,
    /// Drops the polygon when its back faces the viewer.
    cull_back: bool,
    /// A point, line or point sprite: a special primitive (MascotCapsule v3 programming manual §4.4.2).
    special_primitive: bool,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct PolygonVertex {
    position: Vec2,
    inv_w: f32,
    texture_coord: Vec2,
    shade: f32,
    sphere_coord: Vec2,
}

/// A projected, lit point, line or polygon waiting for `flush`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Polygon {
    depth: f32,
    /// 1 for a special primitive, 0 otherwise.
    special_primitive: u32,
    texture: Option<NonZeroU32>,
    sphere_texture: Option<NonZeroU32>,
    attribute: PrimitiveAttribute,
    color: Vec3,
    vertex_count: u32,
    vertices: [PolygonVertex; MAX_VERTICES],
}

/// Transforms, clips, projects and lights the primitives now, so later changes to the layout or effect do not
/// affect them.
pub fn submit_primitives(layout: &Layout, effect: &Effect, primitives: &Primitives, out: &mut Vec<Polygon>) {
    let command = &primitives.command;
    let vertex_count = command.primitive.vertex_count();
    // Points, lines and point sprites are never lit (MascotCapsule v3 programming manual §4.4.2).
    let special_primitive = vertex_count < 3;
    let lit = command.attribute.contains(PrimitiveAttribute::LIGHTING)
        && command.normals != Frequency::None
        && !special_primitive
        && effect.attribute.contains(EnvironmentAttribute::LIGHTING);
    let light = DVec3::from(effect.light).as_vec3();
    let textured = command.texture_coords != Frequency::None;
    let sphere_texture = effect
        .sphere_map()
        .filter(|_| command.attribute.contains(PrimitiveAttribute::SPHERE_MAP) && command.normals != Frequency::None && !special_primitive);

    for index in 0..command.count {
        let first = index * vertex_count;
        let vertices = if command.primitive == Primitive::PointSprites {
            let sprite = &primitives.sprites[command.texture_coords.index(index, first)];
            sprite_corners(layout, primitives.coords[first], sprite)
        } else {
            (first..first + vertex_count)
                .map(|vertex| {
                    let normal = if command.normals == Frequency::None {
                        Vec3::ZERO
                    } else {
                        view_normal(&layout.view, DVec3::from(primitives.normals[command.normals.index(index, vertex)]))
                    };
                    ViewVertex {
                        position: layout.view.transform_point3(primitives.coords[vertex].as_dvec3()).as_vec3(),
                        texture_coord: if textured {
                            primitives.texture_coords[vertex].as_vec2()
                        } else {
                            Vec2::ZERO
                        },
                        shade: if lit { shade(effect.ambient, light, normal) } else { 1.0 },
                        sphere_coord: sphere_coord(normal),
                    }
                })
                .collect()
        };
        let shape = Shape {
            vertices,
            color: if command.colors == Frequency::None {
                Vec3::ONE
            } else {
                Vec4::from(Rgb8Pixel::to_color(primitives.colors[command.colors.index(index, first)])).truncate()
            },
            texture: if textured { primitives.texture } else { None },
            sphere_texture,
            attribute: command.attribute,
            cull_back: false,
            special_primitive,
        };
        queue(layout, effect, shape, out);
    }
}

/// A point sprite at `coord` as a rectangle facing the viewer in view space.
fn sprite_corners(layout: &Layout, coord: IVec3, sprite: &Sprite) -> Vec<ViewVertex> {
    let center = layout.view.transform_point3(coord.as_dvec3()).as_vec3();
    let Mapping { scale, perspective, .. } = layout.projection.mapping(layout.target_size.as_vec2());
    let mut half_size = sprite.size.as_vec2() / 2.0;
    if !sprite.flags.contains(SpriteFlags::PIXEL_SIZE) {
        half_size *= Vec2::new(layout.view.matrix3.x_axis.length() as f32, layout.view.matrix3.y_axis.length() as f32);
    }
    // PIXEL_SIZE in a parallel projection and NO_PERSPECTIVE in a perspective one keep the size on screen, so the
    // projection's scale and depth division are undone. The documents define neither a model size with
    // NO_PERSPECTIVE nor a pixel size with perspective; both are assumed to take one view unit as one pixel.
    let constant_screen_size = if perspective {
        sprite.flags.contains(SpriteFlags::NO_PERSPECTIVE)
    } else {
        sprite.flags.contains(SpriteFlags::PIXEL_SIZE)
    };
    if constant_screen_size {
        let depth = if perspective { center.z } else { 1.0 };
        half_size *= depth / scale;
    }

    let rotation = Vec2::from_angle(sprite.angle.radians() as f32);
    let [top_left, bottom_right] = sprite.texture_coords.map(|coord| coord.as_vec2());
    // Polygon texture coordinates name texel centres. The sprite's corners are assumed to be texel edges: the
    // documents do not say, and the pixel-size sprites seen in use come with a texel rectangle of exactly their size.
    [
        (Vec2::new(-1.0, -1.0), top_left),
        (Vec2::new(1.0, -1.0), Vec2::new(bottom_right.x, top_left.y)),
        (Vec2::new(1.0, 1.0), bottom_right),
        (Vec2::new(-1.0, 1.0), Vec2::new(top_left.x, bottom_right.y)),
    ]
    .into_iter()
    .map(|(corner, texture_coord)| ViewVertex {
        position: center + rotation.rotate(corner * half_size).extend(0.0),
        texture_coord: texture_coord - 0.5,
        shade: 1.0,
        sphere_coord: Vec2::ZERO,
    })
    .collect()
}

/// Transforms each vertex by its bone's posture, lights it, and queues the faces like `submit_primitives`. Each face
/// takes the element of `textures` at its texture index; faces of an index without one are drawn untextured.
pub fn submit_figure(layout: &Layout, effect: &Effect, figure: &PosedModel, textures: &[Option<TextureHandle>], out: &mut Vec<Polygon>) {
    let model = &figure.model;
    // Bones own consecutive runs of vertices; vertices after the last run stay in model space.
    let mut transforms = Vec::with_capacity(model.vertices.len());
    for (bone, posture) in model.bones.iter().zip(&figure.posture) {
        transforms.extend(iter::repeat_n(layout.view * *posture, bone.vertex_count));
    }
    transforms.resize(model.vertices.len(), layout.view);

    let lit = effect.attribute.contains(EnvironmentAttribute::LIGHTING) && model.normals.is_some();
    let light = DVec3::from(effect.light).as_vec3();
    let sphere_texture = effect.sphere_map().filter(|_| model.normals.is_some());
    let view_vertices: Vec<ViewVertex> = model
        .vertices
        .iter()
        .zip(&transforms)
        .enumerate()
        .map(|(index, (&vertex, transform))| {
            let normal = model
                .normals
                .as_ref()
                .map_or(Vec3::ZERO, |normals| view_normal(transform, normals[index]));
            ViewVertex {
                position: transform.transform_point3(vertex.as_dvec3()).as_vec3(),
                texture_coord: Vec2::ZERO,
                shade: if lit { shade(effect.ambient, light, normal) } else { 1.0 },
                sphere_coord: sphere_coord(normal),
            }
        })
        .collect();

    for face in model.faces.iter().filter(|face| figure.patterns.contains(face.pattern)) {
        let (color, texture, texture_coords) = match face.paint {
            Paint::Color(color) => (Vec4::from(color).truncate(), None, [IVec2::ZERO; 4]),
            Paint::Texture { index, coords } => (Vec3::ONE, textures.get(index).copied().flatten(), coords),
        };
        let vertices = face.vertices[..face.vertex_count]
            .iter()
            .zip(texture_coords)
            .map(|(&index, texture_coord)| {
                let vertex = view_vertices[index];
                ViewVertex {
                    texture_coord: texture_coord.as_vec2(),
                    shade: if face.material.contains(Material::LIGHTING) { vertex.shade } else { 1.0 },
                    ..vertex
                }
            })
            .collect();
        let shape = Shape {
            vertices,
            color,
            texture,
            sphere_texture: sphere_texture.filter(|_| face.material.contains(Material::SPECULAR)),
            attribute: PrimitiveAttribute::new(face.material.contains(Material::TRANSPARENT), face.material.blend()),
            cull_back: !face.material.contains(Material::DOUBLE_SIDED),
            special_primitive: false,
        };
        queue(layout, effect, shape, out);
    }
}

/// `normal` turned into view space by `transform`, of unit length.
fn view_normal(transform: &DAffine3, normal: DVec3) -> Vec3 {
    (transform.matrix3 * normal).as_vec3().normalize_or_zero()
}

/// The diffuse lighting factor: `ambient` plus the cosine between the `light` vector and the view-space `normal`.
fn shade(ambient: Fixed, light: Vec3, normal: Vec3) -> f32 {
    ambient.to_f64() as f32 + normal.dot(light).max(0.0)
}

/// Where the view-space `normal` looks up the sphere texture: a circle touching the texture's edges whose centre is
/// reflected by a normal facing the viewer and whose rim by a normal at right angles to the view direction
/// (programming manual §5.2.1).
fn sphere_coord(normal: Vec3) -> Vec2 {
    (normal.truncate() + 1.0) / 2.0
}

/// Clips and projects a shape, drops it if it faces away, and queues what is left.
fn queue(layout: &Layout, effect: &Effect, shape: Shape, out: &mut Vec<Polygon>) {
    let Shape {
        mut vertices,
        color,
        texture,
        sphere_texture,
        attribute,
        cull_back,
        special_primitive,
    } = shape;
    let depth = vertices.iter().map(|vertex| vertex.position.z).sum::<f32>() / vertices.len() as f32;
    let closed = vertices.len() > 2;
    let minimum = vertices.len().min(3);

    let center = layout.center.as_vec2();
    let Mapping {
        near,
        far,
        scale,
        perspective,
    } = layout.projection.mapping(layout.target_size.as_vec2());
    vertices = clip(vertices, closed, near, |z| z >= near);
    vertices = clip(vertices, closed, far, |z| z <= far);
    let projected: Vec<PolygonVertex> = vertices
        .iter()
        .map(|vertex| {
            let w = if perspective { vertex.position.z } else { 1.0 };
            PolygonVertex {
                position: center + scale * vertex.position.truncate() / w,
                inv_w: 1.0 / w,
                texture_coord: vertex.texture_coord,
                shade: vertex.shade,
                sphere_coord: vertex.sphere_coord,
            }
        })
        .collect();
    if projected.len() < minimum {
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
        special_primitive: special_primitive as u32,
        texture: texture.map(|handle| handle.0),
        sphere_texture: sphere_texture.map(|handle| handle.0),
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
                sphere_coord: previous.sphere_coord.lerp(current.sphere_coord, t),
            });
        }
        if inside {
            out.push(current);
        }
        previous = current;
    }
    out
}

/// Where `flush` draws points, lines and point sprites, the special primitives of the MascotCapsule v3 programming
/// manual §4.4.2.
pub enum SpecialPrimitiveOrder {
    /// Sorted by depth together with the polygons.
    Depth,
    /// After the polygons, sorted by depth among themselves.
    OnTop,
}

/// Draws the polygons far to near without a depth buffer (painter's algorithm, MascotCapsule v3 programming
/// manual §4.2.4), placing points, lines and point sprites by `order`; `texture` resolves the handles given at
/// submission and is called at most once per distinct handle.
pub fn flush(
    polygons: &mut [Polygon],
    target: &mut Target,
    order: SpecialPrimitiveOrder,
    mut texture: impl FnMut(TextureHandle) -> Result<Option<Texture>>,
) -> Result<()> {
    let layer = |polygon: &Polygon| match order {
        SpecialPrimitiveOrder::Depth => 0,
        SpecialPrimitiveOrder::OnTop => polygon.special_primitive,
    };
    polygons.sort_by(|a, b| layer(a).cmp(&layer(b)).then(b.depth.total_cmp(&a.depth)));

    let mut textures = BTreeMap::new();
    let mut resolve = |handle: Option<NonZeroU32>| -> Result<Option<Texture>> {
        let Some(handle) = handle else {
            return Ok(None);
        };
        if let Entry::Vacant(entry) = textures.entry(handle) {
            entry.insert(texture(TextureHandle(handle))?);
        }
        Ok(textures[&handle].clone())
    };
    let mut states = BTreeMap::new();
    for polygon in polygons.iter() {
        let state = match states.entry((polygon.texture, polygon.sphere_texture)) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(FragmentState {
                cull: Cull::None,
                textures: [
                    resolve(polygon.texture)?,
                    // The sphere texture's colour is added to the polygon's (programming manual §5.2.1).
                    resolve(polygon.sphere_texture)?.map(|sphere_texture| Texture {
                        wrap_s: Wrap::Clamp,
                        wrap_t: Wrap::Clamp,
                        combine: Combine::Add,
                        ..sphere_texture
                    }),
                ],
                depth_test: false,
                depth_write: false,
                ..Default::default()
            }),
        };
        (state.blend, state.blend_equation) = match polygon.attribute.blend() {
            Blend::Normal => ((BlendFactor::One, BlendFactor::Zero), BlendEquation::Add),
            Blend::Half => ((BlendFactor::Constant(0.5), BlendFactor::Constant(0.5)), BlendEquation::Add),
            Blend::Add => ((BlendFactor::One, BlendFactor::One), BlendEquation::Add),
            Blend::Sub => ((BlendFactor::One, BlendFactor::One), BlendEquation::ReverseSubtract),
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
                tex_coords: [((vertex.texture_coord + 0.5) / texture_size).extend(1.0), vertex.sphere_coord.extend(1.0)],
            })
            .collect();
        match vertices[..] {
            // A point covers the one pixel that a line one pixel long starting at it covers.
            [point] => rasterizer::line(
                target,
                [
                    point,
                    ScreenVertex {
                        position: point.position + Vec3::X,
                        ..point
                    },
                ],
                state,
            ),
            [start, end] => rasterizer::line(target, [start, end], state),
            _ => {
                for index in 1..vertices.len() - 1 {
                    rasterizer::triangle(target, [vertices[0], vertices[index], vertices[index + 1]], state);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use alloc::{vec, vec::Vec};

    use wie_backend::{
        canvas::{ArgbPixel, Canvas, Clip, ImageBufferCanvas, VecImageBuffer},
        render::texture::{Combine, Wrap},
    };

    use super::*;
    use crate::mbac::{Face, Model, PatternMask};

    #[test]
    fn flush_draws_nearer_polygons_over_farther_ones_and_special_primitives_on_top() {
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
            sphere_texture: None,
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
            sprites: &[],
            colors: &[0xff0000, 0x00ff00],
            texture: None,
        };
        let mut polygons = Vec::new();
        submit_primitives(&layout, &effect, &primitives, &mut polygons);
        // A farther yellow line over pixels (0, 0)-(1, 0) and a white point at (0, 1), both on the red quad.
        let line = [vec![0, 0, 50, 2, 0, 50], vec![], vec![], vec![0xffff00]];
        submit_primitives(
            &layout,
            &effect,
            &Primitives::new(Command::decode(0x0201_0400).unwrap(), &line, None),
            &mut polygons,
        );
        let point = [vec![0, 1, 50], vec![], vec![], vec![0xffffff]];
        submit_primitives(
            &layout,
            &effect,
            &Primitives::new(Command::decode(0x0101_0400).unwrap(), &point, None),
            &mut polygons,
        );

        let background = 0xff0000ff;
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::from_raw(4, 4, vec![background; 16]));
        let clip = Clip {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        flush(
            &mut polygons,
            &mut Target::new(&mut canvas, None, false, clip, clip),
            SpecialPrimitiveOrder::OnTop,
            |_| Ok(None),
        )
        .unwrap();

        let pixel = |x, y| ArgbPixel::from_color(canvas.image().get_pixel(x, y));
        assert_eq!([pixel(1, 1), pixel(2, 2), pixel(3, 3)], [0xffff0000, 0xff00ff00, background]);
        assert_eq!(
            [pixel(0, 0), pixel(1, 0), pixel(2, 0), pixel(0, 1)],
            [0xffffff00, 0xffffff00, background, 0xffffffff]
        );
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
            sphere_texture: None,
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
            sprites: &[],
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
            sphere_texture: None,
        };
        let model = Model {
            vertices: vec![IVec3::new(0, 0, 1), IVec3::new(2, 0, 1), IVec3::new(0, 2, 1)],
            normals: None,
            faces: vec![Face {
                pattern: 0,
                material: Material::LIGHTING,
                vertices: [0, 1, 2, 0],
                vertex_count: 3,
                paint: Paint::Texture {
                    index: 0,
                    coords: [IVec2::ZERO; 4],
                },
            }],
            bones: Vec::new(),
        };
        let figure = PosedModel {
            model,
            posture: Vec::new(),
            patterns: PatternMask::BASE,
        };

        let mut polygons = Vec::new();
        submit_figure(&layout, &effect, &figure, &[], &mut polygons);

        let [polygon] = &polygons[..] else { panic!("one polygon expected") };
        assert!(polygon.vertices[..3].iter().all(|vertex| vertex.shade == 1.0));
    }

    #[test]
    fn figure_faces_sample_the_texture_of_their_index() {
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
            sphere_texture: None,
        };
        // A quad over pixels 0-1 of texture 1 and one over pixels 2-3 of texture 0.
        let face = |x: usize, index| Face {
            pattern: 0,
            material: Material::empty(),
            vertices: [x, x + 1, x + 4, x + 3],
            vertex_count: 4,
            paint: Paint::Texture {
                index,
                coords: [IVec2::ZERO; 4],
            },
        };
        let model = Model {
            vertices: [(0, 0), (2, 0), (4, 0), (0, 4), (2, 4), (4, 4)].map(|(x, y)| IVec3::new(x, y, 1)).into(),
            normals: None,
            faces: vec![face(0, 1), face(1, 0)],
            bones: Vec::new(),
        };
        let figure = PosedModel {
            model,
            posture: Vec::new(),
            patterns: PatternMask::BASE,
        };
        let mut polygons = Vec::new();
        submit_figure(&layout, &effect, &figure, &[TextureHandle::new(1), TextureHandle::new(2)], &mut polygons);

        let (red, green) = (0xffff0000, 0xff00ff00);
        let texture = |color: u32| Texture {
            pixels: [ArgbPixel::to_color(color)].into(),
            width: 1,
            height: 1,
            has_color: true,
            has_alpha: false,
            wrap_s: Wrap::Clamp,
            wrap_t: Wrap::Clamp,
            combine: Combine::Modulate,
        };
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::from_raw(4, 4, vec![0xff000000; 16]));
        let clip = Clip {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        flush(
            &mut polygons,
            &mut Target::new(&mut canvas, None, false, clip, clip),
            SpecialPrimitiveOrder::OnTop,
            |handle| Ok(Some(texture([red, green][handle.get() as usize - 1]))),
        )
        .unwrap();

        let pixel = |x, y| ArgbPixel::from_color(canvas.image().get_pixel(x, y));
        assert_eq!([pixel(1, 1), pixel(2, 1)], [green, red]);
    }

    #[test]
    fn figures_draw_the_base_and_the_selected_patterns() {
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
            sphere_texture: None,
        };
        // A triangle per pattern 0, 1, 2 and 32 at depth pattern + 1.
        let patterns = [0, 1, 2, 32];
        let model = Model {
            vertices: patterns
                .iter()
                .flat_map(|&pattern| [(0, 0), (2, 0), (0, 2)].map(|(x, y)| IVec3::new(x, y, pattern as i32 + 1)))
                .collect(),
            normals: None,
            faces: patterns
                .iter()
                .enumerate()
                .map(|(index, &pattern)| Face {
                    pattern,
                    material: Material::DOUBLE_SIDED,
                    vertices: [index * 3, index * 3 + 1, index * 3 + 2, 0],
                    vertex_count: 3,
                    paint: Paint::Texture {
                        index: 0,
                        coords: [IVec2::ZERO; 4],
                    },
                })
                .collect(),
            bones: Vec::new(),
        };
        let figure = PosedModel {
            model,
            posture: Vec::new(),
            // Bit 0 selects pattern 32.
            patterns: PatternMask(1 << 2 | 1),
        };

        let mut polygons = Vec::new();
        submit_figure(&layout, &effect, &figure, &[], &mut polygons);

        assert_eq!(polygons.iter().map(|polygon| polygon.depth).collect::<Vec<_>>(), [1.0, 3.0, 33.0]);
    }

    #[test]
    fn submit_shades_per_vertex_normals() {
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
            light: Effect::light_vector(IVec3::Z, Fixed::ONE),
            sphere_texture: None,
        };
        // Only the first normal faces the light, which travels along +z.
        let arrays = [vec![0, 0, 1, 2, 0, 1, 0, 2, 1], vec![0, 0, -4096, 0, 0, 4096, 4096, 0, 0], vec![], vec![]];
        let mut polygons = Vec::new();
        submit_primitives(
            &layout,
            &effect,
            &Primitives::new(Command::decode(0x0301_0301).unwrap(), &arrays, None),
            &mut polygons,
        );
        assert_eq!(
            polygons[0].vertices[..3].iter().map(|vertex| vertex.shade).collect::<Vec<_>>(),
            [1.0, 0.0, 0.0]
        );
    }

    #[test]
    fn sphere_maps_add_the_texel_the_view_space_normal_points_at() {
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
        // Sphere mapping needs no light.
        let effect = Effect {
            attribute: EnvironmentAttribute::SPHERE_MAP,
            ambient: Fixed(0),
            light: Zeroable::zeroed(),
            sphere_texture: TextureHandle::new(1),
        };
        // Two black quads facing the viewer, the left one tilted up and left, the right one down and right.
        let arrays = [
            vec![0, 0, 1, 2, 0, 1, 2, 4, 1, 0, 4, 1, 2, 0, 1, 4, 0, 1, 4, 4, 1, 2, 4, 1],
            vec![-4096, -4096, -4096, 4096, 4096, -4096],
            vec![],
            vec![0, 0],
        ];
        let mut polygons = Vec::new();
        submit_primitives(
            &layout,
            &effect,
            &Primitives::new(Command::decode(0x0402_0a02).unwrap(), &arrays, None),
            &mut polygons,
        );

        let (red, green, blue, white) = (0xffff0000, 0xff00ff00, 0xff0000ff, 0xffffffff);
        let sphere_texture = Texture {
            pixels: [red, green, blue, white].map(ArgbPixel::to_color).into(),
            width: 2,
            height: 2,
            has_color: true,
            has_alpha: false,
            wrap_s: Wrap::Repeat,
            wrap_t: Wrap::Repeat,
            combine: Combine::Modulate,
        };
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::from_raw(4, 4, vec![0xff000000; 16]));
        let clip = Clip {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        flush(
            &mut polygons,
            &mut Target::new(&mut canvas, None, false, clip, clip),
            SpecialPrimitiveOrder::OnTop,
            |_| Ok(Some(sphere_texture.clone())),
        )
        .unwrap();

        let pixel = |x, y| ArgbPixel::from_color(canvas.image().get_pixel(x, y));
        assert_eq!([pixel(0, 0), pixel(3, 3)], [red, white]);
    }

    #[test]
    fn point_sprites_cover_their_size_and_map_their_texel_rectangle() {
        // Two pixels per view unit.
        let layout = Layout {
            view: DAffine3::IDENTITY,
            projection: Projection::Orthographic {
                near: 0,
                far: 100,
                width: 4,
                height: 4,
            },
            center: IVec2::new(4, 4),
            target_size: IVec2::new(8, 8),
        };
        let effect = Effect {
            attribute: EnvironmentAttribute::empty(),
            ambient: Fixed::ONE,
            light: Zeroable::zeroed(),
            sphere_texture: None,
        };
        // One view unit (two pixels) square around pixel (2, 2) showing texels (1, 1)-(2, 2), and two pixels
        // square around pixel (6, 6) showing texels (0, 0)-(1, 1).
        let arrays = [
            vec![-1, -1, 10, 1, 1, 10],
            vec![],
            vec![1, 1, 0, 1, 1, 3, 3, 0, 2, 2, 0, 0, 0, 2, 2, 1],
            vec![],
        ];
        let mut polygons = Vec::new();
        submit_primitives(
            &layout,
            &effect,
            &Primitives::new(Command::decode(0x0502_2000).unwrap(), &arrays, TextureHandle::new(1)),
            &mut polygons,
        );

        let texel = |x: u32, y: u32| 0xff000000 | (x * 0x40) << 16 | (y * 0x40) << 8;
        let texture = || Texture {
            pixels: (0..16).map(|index| ArgbPixel::to_color(texel(index % 4, index / 4))).collect(),
            width: 4,
            height: 4,
            has_color: true,
            has_alpha: false,
            wrap_s: Wrap::Clamp,
            wrap_t: Wrap::Clamp,
            combine: Combine::Replace,
        };
        let background = 0xff0000ff;
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::from_raw(8, 8, vec![background; 64]));
        let clip = Clip {
            x: 0,
            y: 0,
            width: 8,
            height: 8,
        };
        flush(
            &mut polygons,
            &mut Target::new(&mut canvas, None, false, clip, clip),
            SpecialPrimitiveOrder::OnTop,
            |_| Ok(Some(texture())),
        )
        .unwrap();

        let diagonal: Vec<_> = (0..8).map(|i| ArgbPixel::from_color(canvas.image().get_pixel(i, i))).collect();
        assert_eq!(
            diagonal,
            [
                background,
                texel(1, 1),
                texel(2, 2),
                background,
                background,
                texel(0, 0),
                texel(1, 1),
                background
            ]
        );
    }
}
