use alloc::{vec, vec::Vec};

use glam::{Mat4, Vec2, Vec3, Vec4};
use wie_backend::{
    canvas::{ArgbPixel, Canvas, Clip, PixelType},
    render::{
        fragment::{BlendFactor, FragmentState},
        lighting::{Light as RenderLight, LightSource, Material, Spot},
        target::Target,
        texture::{Combine, TEXTURE_UNITS, Texture, Wrap},
        vertex::{self, Vertex, VertexState},
    },
};
use wie_m3g_core::{
    geometry::{Ray, SpriteQuad},
    lighting::LightMode,
};

use super::scene::{
    Appearance, Coordinates, Graphics3D, Handle, Kind, Light, Mesh, RayIntersection, Scene, Sprite3D, Texture2D, VertexArray, VertexBuffer,
};

const MAX_LIGHTS: usize = 8;

enum Traversal {
    Render,
    Pick,
}

struct Visible<'a> {
    node: Handle,
    geometry: Geometry<'a>,
    appearance: &'a Appearance,
    /// The transform to the coordinates of the traversed root.
    model: Mat4,
    scope: i32,
    alpha: f32,
}

enum Geometry<'a> {
    Submesh { mesh: &'a Mesh, index: usize },
    Sprite(&'a Sprite3D),
}

struct PlacedLight<'a> {
    light: &'a Light,
    model: Mat4,
    scope: i32,
}

struct View {
    camera: Mat4,
    projection: Mat4,
    viewport: Vec2,
    lights: Vec<ScopedLight>,
}

struct ScopedLight {
    light: RenderLight,
    scope: i32,
}

struct Draw<'a> {
    layer: i8,
    /// Eye-space depth for blended draws; None for opaque draws.
    distance: Option<f32>,
    vertex_state: VertexState,
    vertices: Vec<Vertex>,
    triangles: &'a [[usize; 3]],
    fragment_state: FragmentState,
}

impl Scene {
    pub fn render_world(&self, graphics: &Graphics3D, world: Handle, canvas: &mut dyn Canvas) {
        let clip = Clip {
            x: 0,
            y: 0,
            width: canvas.image().width(),
            height: canvas.image().height(),
        };
        let mut depth = vec![1.0; (clip.width * clip.height) as usize];
        let mut target = Target::new(canvas, Some(&mut depth), false, graphics.viewport, clip);
        let Some(Kind::World(world_object)) = self.kind(world) else { return };
        if let Some(Kind::Background(background)) = self.kind(world_object.background) {
            target.clear(background.color_clear.then_some(|_, _| background.color), background.depth_clear);
        } else {
            target.clear(Some(|_, _| ArgbPixel::to_color(0)), true);
        }

        let Some(mut draws) = self.draws(graphics, world, world_object.active_camera) else {
            tracing::warn!("World {world:?} has no usable camera");
            return;
        };
        // Within a layer, opaque draws come first, then blended draws back to front.
        draws.sort_by(|a, b| {
            a.layer.cmp(&b.layer).then_with(|| match (a.distance, b.distance) {
                (Some(a), Some(b)) => b.total_cmp(&a),
                _ => a.distance.is_some().cmp(&b.distance.is_some()),
            })
        });
        for draw in draws {
            vertex::draw(&mut target, &draw.vertices, draw.triangles, &draw.vertex_state, &draw.fragment_state);
        }
    }

    fn draws(&self, graphics: &Graphics3D, world: Handle, camera: Handle) -> Option<Vec<Draw<'_>>> {
        let Some(Kind::Camera(projection)) = self.kind(camera) else {
            return None;
        };
        let camera_scope = self.node(camera)?.scope;
        let camera_to_world = self.transform_to(camera, world)?;
        let (visibles, lights) = self.collect(world, Traversal::Render);
        let mut view = View {
            camera: camera_to_world.try_inverse()?,
            projection: projection.matrix()?,
            viewport: Vec2::new(graphics.viewport.width as f32, graphics.viewport.height as f32),
            lights: Vec::new(),
        };
        for placed in lights {
            view.lights.push(ScopedLight {
                light: placed.light.in_view(view.camera * placed.model),
                scope: placed.scope,
            });
        }
        let draws = visibles
            .iter()
            .filter(|visible| visible.scope & camera_scope != 0)
            .filter_map(|visible| match visible.geometry {
                Geometry::Submesh { mesh, index } => self.submesh_draw(visible, mesh, index, &view),
                Geometry::Sprite(sprite) => self.sprite_draw(visible, sprite, &view),
            })
            .collect();
        Some(draws)
    }

    /// The enabled geometry and lights under `root`, whose own transform does not apply.
    fn collect(&self, root: Handle, traversal: Traversal) -> (Vec<Visible<'_>>, Vec<PlacedLight<'_>>) {
        let mut stack = vec![(root, Mat4::IDENTITY, 1.0)];
        let mut visibles = Vec::new();
        let mut lights = Vec::new();
        while let Some((handle, parent, parent_alpha)) = stack.pop() {
            let Some(object) = self.object(handle) else { continue };
            let (Some(node), Some(transformable)) = (&object.node, &object.transformable) else {
                continue;
            };
            let enabled = match traversal {
                Traversal::Render => node.rendering,
                Traversal::Pick => node.picking,
            };
            if !enabled {
                continue;
            }
            let alpha = parent_alpha * node.alpha;
            let model = if handle == root { parent } else { parent * transformable.composite() };
            let mut show = |geometry, appearance| {
                if let Some(Kind::Appearance(appearance)) = self.kind(appearance) {
                    visibles.push(Visible {
                        node: handle,
                        geometry,
                        appearance,
                        model,
                        scope: node.scope,
                        alpha,
                    });
                }
            };
            match &object.kind {
                Kind::Light(light) => lights.push(PlacedLight {
                    light,
                    model,
                    scope: node.scope,
                }),
                Kind::Mesh(mesh) => {
                    for (index, submesh) in mesh.submeshes.iter().enumerate() {
                        show(Geometry::Submesh { mesh, index }, submesh.appearance);
                    }
                }
                Kind::Sprite3D(sprite) => show(Geometry::Sprite(sprite), sprite.appearance),
                _ => stack.extend(self.children(handle).iter().rev().map(|&child| (child, model, alpha))),
            }
        }
        (visibles, lights)
    }

    fn sprite_draw(&self, visible: &Visible<'_>, sprite: &Sprite3D, view: &View) -> Option<Draw<'_>> {
        let Some(Kind::Image2D(image)) = self.kind(sprite.image) else {
            return None;
        };
        let quad = SpriteQuad::project(
            view.camera * visible.model,
            view.projection,
            (!sprite.scaled).then_some(view.viewport),
            Vec2::new(sprite.crop_x as f32, sprite.crop_y as f32),
            Vec2::new(sprite.crop_width as f32, sprite.crop_height as f32),
            Vec2::new(image.width as f32, image.height as f32),
        )?;
        let mut fragment_state = self.fragment_state(visible.appearance);
        fragment_state.textures[0] = self.texture(&Texture2D {
            image: sprite.image,
            combine: Combine::Modulate,
            wrap_s: Wrap::Clamp,
            wrap_t: Wrap::Clamp,
        });
        Some(Draw {
            layer: visible.appearance.layer,
            distance: is_blended(&fragment_state).then_some(-quad.eye_z),
            // The quad is projected already. The depth of its origin applies to all of it.
            vertex_state: VertexState {
                projection: Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::ZERO, Vec4::new(0.0, 0.0, quad.depth, 1.0)),
                ..Default::default()
            },
            vertices: quad.vertices(visible.alpha),
            triangles: &[[0, 1, 2], [2, 1, 3]],
            fragment_state,
        })
    }

    fn submesh_draw(&self, visible: &Visible<'_>, mesh: &Mesh, index: usize, view: &View) -> Option<Draw<'_>> {
        let model_view = view.camera * visible.model;
        let mut fragment_state = self.fragment_state(visible.appearance);
        let mut vertex_state = VertexState {
            model_view,
            projection: view.projection,
            ..Default::default()
        };
        if let Some(Kind::PolygonMode(mode)) = self.kind(visible.appearance.polygon_mode) {
            vertex_state.flat = mode.flat;
            vertex_state.two_sided = mode.two_sided;
            vertex_state.local_viewer = mode.local_viewer;
        }
        if let Some(Kind::Material(material)) = self.kind(visible.appearance.material) {
            vertex_state.material = Some(Material {
                diffuse: material.diffuse * Vec4::new(1.0, 1.0, 1.0, visible.alpha),
                ..*material
            });
            vertex_state.lights = view
                .lights
                .iter()
                .filter(|scoped| scoped.scope & visible.scope != 0)
                .take(MAX_LIGHTS)
                .map(|scoped| scoped.light)
                .collect();
        }
        for (unit, &texture) in visible.appearance.textures.iter().take(TEXTURE_UNITS).enumerate() {
            if let Some(Kind::Texture2D(texture)) = self.kind(texture) {
                fragment_state.textures[unit] = self.texture(texture);
            }
        }
        let vertices = self.vertices(visible, mesh)?;
        let distance = is_blended(&fragment_state).then(|| {
            let center = vertices.iter().map(|vertex| vertex.position).sum::<Vec4>() / vertices.len() as f32;
            -(model_view * center).z
        });
        Some(Draw {
            layer: visible.appearance.layer,
            distance,
            vertex_state,
            vertices,
            triangles: self.triangles(mesh, index)?,
            fragment_state,
        })
    }

    fn triangles(&self, mesh: &Mesh, submesh: usize) -> Option<&[[usize; 3]]> {
        match self.kind(mesh.submeshes[submesh].indices) {
            Some(Kind::TriangleStripArray(triangles)) => Some(triangles),
            _ => None,
        }
    }

    fn fragment_state(&self, appearance: &Appearance) -> FragmentState {
        let mut state = FragmentState::default();
        if let Some(Kind::CompositingMode(mode)) = self.kind(appearance.compositing_mode) {
            state.blend = mode.blend;
            state.depth_test = mode.depth_test;
            state.depth_write = mode.depth_write;
            state.color_write = mode.color_write;
            state.alpha_write = mode.alpha_write;
            state.alpha_threshold = mode.alpha_threshold;
            state.depth_offset_factor = mode.depth_offset_factor;
            state.depth_offset_units = mode.depth_offset_units;
        }
        if let Some(Kind::PolygonMode(mode)) = self.kind(appearance.polygon_mode) {
            state.cull = mode.cull;
            state.clockwise = mode.clockwise;
        }
        state
    }

    fn texture(&self, texture: &Texture2D) -> Option<Texture> {
        let Some(Kind::Image2D(image)) = self.kind(texture.image) else {
            return None;
        };
        Some(Texture {
            pixels: image.pixels.clone(),
            width: image.width,
            height: image.height,
            has_color: image.has_color,
            has_alpha: image.has_alpha,
            wrap_s: texture.wrap_s.clone(),
            wrap_t: texture.wrap_t.clone(),
            combine: texture.combine.clone(),
        })
    }

    fn vertices(&self, visible: &Visible<'_>, mesh: &Mesh) -> Option<Vec<Vertex>> {
        let Some(Kind::VertexBuffer(buffer)) = self.kind(mesh.vertices) else {
            return None;
        };
        let positions = self.morphed(mesh, buffer, |buffer| self.vectors(buffer.positions.array))?;
        let mut default_color = self.morphed(mesh, buffer, |buffer| Some(vec![Vec4::from(buffer.default_color)]))?[0];
        default_color.w *= visible.alpha;
        let mut vertices: Vec<_> = positions
            .into_iter()
            .map(|position| Vertex {
                position: buffer.positions.apply(position).extend(1.0),
                color: default_color,
                normal: Vec3::Z,
                tex_coords: [Vec3::Z; TEXTURE_UNITS],
            })
            .collect();
        if let Some(normals) = self.morphed(mesh, buffer, |buffer| self.vectors(buffer.normals)) {
            for (vertex, normal) in vertices.iter_mut().zip(normals) {
                // Both ends of the integer range map to -1 and 1. The length is normalized later, so the range is left out.
                vertex.normal = normal * 2.0 + Vec3::ONE;
            }
        }
        if let Some(colors) = self.morphed(mesh, buffer, |buffer| self.colors(buffer.colors)) {
            for (vertex, mut color) in vertices.iter_mut().zip(colors) {
                color.w *= visible.alpha;
                vertex.color = color;
            }
        }
        let textures = visible.appearance.textures.iter().take(TEXTURE_UNITS);
        for (unit, (&texture, coordinates)) in textures.zip(&buffer.tex_coords).enumerate() {
            let values = self.morphed(mesh, buffer, |buffer| self.vectors(buffer.tex_coords.get(unit)?.array));
            let (Some(transformable), Some(values)) = (self.transformable(texture), values) else {
                continue;
            };
            let transform = transformable.composite();
            for (vertex, value) in vertices.iter_mut().zip(values) {
                let uv = transform * coordinates.apply(value).extend(1.0);
                vertex.tex_coords[unit] = Vec3::new(uv.x, uv.y, uv.w);
            }
        }
        Some(vertices)
    }

    /// Reads an attribute of the base vertices and moves it towards the morph targets by their weights.
    fn morphed<T>(&self, mesh: &Mesh, base: &VertexBuffer, read: impl Fn(&VertexBuffer) -> Option<Vec<T>>) -> Option<Vec<T>>
    where
        T: Copy + core::ops::Sub<Output = T> + core::ops::Mul<f32, Output = T> + core::ops::AddAssign,
    {
        let originals = read(base)?;
        let mut values = originals.clone();
        for target in &mesh.morph_targets {
            let Some(Kind::VertexBuffer(buffer)) = self.kind(target.vertices) else {
                continue;
            };
            let Some(targets) = read(buffer) else { continue };
            for ((value, &original), target_value) in values.iter_mut().zip(&originals).zip(targets) {
                *value += (target_value - original) * target.weight;
            }
        }
        Some(values)
    }

    fn vectors(&self, array: Handle) -> Option<Vec<Vec3>> {
        match self.kind(array) {
            Some(Kind::VertexArray(array)) => Some(array.vectors().collect()),
            _ => None,
        }
    }

    fn colors(&self, array: Handle) -> Option<Vec<Vec4>> {
        match self.kind(array) {
            Some(Kind::VertexArray(array)) => Some(array.colors().collect()),
            _ => None,
        }
    }

    /// The closest mesh under `group` that `ray`, in the coordinates of `group`, hits.
    pub fn pick(&self, group: Handle, scope: i32, ray: Ray) -> Option<RayIntersection> {
        let mut limit = f32::INFINITY;
        let mut closest = None;
        let (visibles, _) = self.collect(group, Traversal::Pick);
        for visible in visibles.iter().filter(|visible| visible.scope & scope != 0) {
            // A sprite has no extent without a camera.
            let Geometry::Submesh { mesh, index } = visible.geometry else {
                continue;
            };
            let (Some(vertices), Some(triangles)) = (self.vertices(visible, mesh), self.triangles(mesh, index)) else {
                continue;
            };
            let state = self.fragment_state(visible.appearance);
            if let Some(hit) = ray.intersect(visible.model, &vertices, triangles, &state, index, limit) {
                limit = hit.distance;
                closest = Some((visible.node, hit));
            }
        }
        let (node, hit) = closest?;
        Some(RayIntersection {
            ray,
            distance: hit.distance,
            node,
            submesh: hit.submesh,
        })
    }
}

fn is_blended(state: &FragmentState) -> bool {
    state.blend != (BlendFactor::One, BlendFactor::Zero)
}

impl Coordinates {
    fn apply(&self, value: Vec3) -> Vec3 {
        value * self.scale + self.bias
    }
}

impl VertexArray {
    pub fn vectors(&self) -> impl Iterator<Item = Vec3> {
        self.values
            .chunks_exact(self.component_count)
            .map(|v| Vec3::new(v[0].into(), v[1].into(), v.get(2).copied().unwrap_or_default().into()))
    }

    fn colors(&self) -> impl Iterator<Item = Vec4> {
        // Colour components are unsigned bytes, unlike all others.
        self.values.chunks_exact(self.component_count).map(|v| {
            let component = |index| f32::from(v.get(index).map_or(u8::MAX, |&value| value as u8)) / 255.0;
            Vec4::new(component(0), component(1), component(2), component(3))
        })
    }
}

impl Light {
    fn in_view(&self, model_view: Mat4) -> RenderLight {
        let axis = model_view.z_axis.truncate().normalize_or_zero();
        let point = |spot| LightSource::Point {
            position: model_view.w_axis.truncate(),
            attenuation: self.attenuation,
            spot,
        };
        RenderLight {
            source: match self.mode {
                LightMode::Ambient => LightSource::Ambient,
                LightMode::Directional => LightSource::Directional { toward_light: axis },
                LightMode::Omni => point(None),
                LightMode::Spot => point(Some(Spot {
                    direction: -axis,
                    cutoff_cos: self.spot_cutoff_cos,
                    exponent: self.spot_exponent,
                })),
            },
            intensity: Vec4::from(self.color).truncate() * self.intensity,
        }
    }
}
