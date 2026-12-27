use alloc::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    vec,
    vec::Vec,
};

use glam::{Mat4, Quat, Vec3};
use wie_backend::{
    canvas::{Clip, Color},
    render::{
        fragment::{BlendFactor, Cull},
        lighting::Material,
        texture::{Combine, Wrap},
    },
};
use wie_m3g_core::{animation::Keyframes, geometry::Ray, projection::Projection};

/// The number by which scripts and scene objects refer to an engine object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Handle(pub i32);

impl Handle {
    pub const NULL: Self = Self(0);
    /// The one Graphics3D object of the engine.
    pub const GRAPHICS3D: Self = Self(1);

    pub fn is_null(self) -> bool {
        self == Self::NULL
    }
}

pub struct Object {
    /// How many times the script was given a handle to the object that it has not released.
    pub script_handles: u32,
    /// How many times other objects refer to the object.
    pub references: u32,
    pub user_id: i32,
    pub user_parameters: BTreeMap<i32, Vec<u8>>,
    pub animation_tracks: Vec<Handle>,
    /// Present on nodes and textures.
    pub transformable: Option<Transformable>,
    pub node: Option<Node>,
    pub kind: Kind,
}

impl From<Kind> for Object {
    fn from(kind: Kind) -> Self {
        Self {
            script_handles: 0,
            references: 0,
            user_id: 0,
            user_parameters: BTreeMap::new(),
            animation_tracks: Vec::new(),
            transformable: None,
            node: None,
            kind,
        }
    }
}

pub enum Kind {
    AnimationController(AnimationController),
    AnimationTrack(AnimationTrack),
    Appearance(Appearance),
    Background(Background),
    Camera(Projection),
    CompositingMode(CompositingMode),
    Graphics3D(Graphics3D),
    Group { children: Vec<Handle> },
    Image2D(Image2D),
    KeyframeSequence(Keyframes),
    Light(Light),
    Material(Material),
    Mesh(Mesh),
    PolygonMode(PolygonMode),
    RayIntersection(Option<RayIntersection>),
    Sprite3D(Sprite3D),
    Texture2D(Texture2D),
    Transform(Mat4),
    TriangleStripArray(Vec<[usize; 3]>),
    VertexArray(VertexArray),
    VertexBuffer(VertexBuffer),
    World(World),
}

pub struct Transformable {
    pub translation: Vec3,
    pub orientation: Quat,
    pub scale: Vec3,
    pub matrix: Mat4,
}

impl Default for Transformable {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            scale: Vec3::ONE,
            matrix: Mat4::IDENTITY,
        }
    }
}

impl Transformable {
    /// The rotation of an angle in degrees followed by its axis.
    pub fn rotation([degrees, x, y, z]: [f32; 4]) -> Quat {
        // An angle of zero needs no valid axis.
        if degrees == 0.0 {
            return Quat::IDENTITY;
        }
        Quat::from_axis_angle(Vec3::new(x, y, z).normalize_or(Vec3::Z), degrees.to_radians())
    }

    pub fn composite(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.orientation, self.translation) * self.matrix
    }
}

pub struct Node {
    pub parent: Handle,
    pub rendering: bool,
    pub picking: bool,
    pub alpha: f32,
    pub scope: i32,
    pub z_alignment: Option<Alignment>,
    pub y_alignment: Option<Alignment>,
}

/// What an axis of a node points at.
#[derive(Clone, Copy)]
pub struct Alignment {
    /// The node aligned to, or null for the one given to the align call.
    pub reference: Handle,
    pub target: AlignmentTarget,
}

#[derive(Clone, Copy)]
pub enum AlignmentTarget {
    Origin,
    Axis(Vec3),
}

pub struct AnimationController {
    pub speed: f32,
    pub weight: f32,
    pub active_start: i32,
    pub active_end: i32,
    pub reference_position: f32,
    pub reference_world_time: i32,
}

impl AnimationController {
    pub fn position(&self, world_time: i32) -> f32 {
        self.reference_position + self.speed * (i64::from(world_time) - i64::from(self.reference_world_time)) as f32
    }
}

pub struct AnimationTrack {
    pub sequence: Handle,
    pub controller: Handle,
    pub property: Property,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Property {
    Alpha,
    MorphWeights,
    Orientation,
    Pickability,
    Scale,
    Translation,
    Visibility,
    Unknown(i32),
}

impl From<i32> for Property {
    fn from(value: i32) -> Self {
        match value {
            256 => Self::Alpha,
            266 => Self::MorphWeights,
            268 => Self::Orientation,
            269 => Self::Pickability,
            270 => Self::Scale,
            275 => Self::Translation,
            276 => Self::Visibility,
            _ => Self::Unknown(value),
        }
    }
}

pub struct Appearance {
    pub layer: i8,
    pub compositing_mode: Handle,
    pub polygon_mode: Handle,
    pub material: Handle,
    pub textures: Vec<Handle>,
}

pub struct Background {
    pub color: Color,
    pub color_clear: bool,
    pub depth_clear: bool,
}

pub struct CompositingMode {
    pub blend: (BlendFactor, BlendFactor),
    pub depth_test: bool,
    pub depth_write: bool,
    pub color_write: bool,
    pub alpha_write: bool,
    pub alpha_threshold: f32,
    pub depth_offset_factor: f32,
    pub depth_offset_units: f32,
}

pub struct PolygonMode {
    pub cull: Cull,
    pub flat: bool,
    pub clockwise: bool,
    pub two_sided: bool,
    pub local_viewer: bool,
}

pub struct Graphics3D {
    pub width: u32,
    pub height: u32,
    pub viewport: Clip,
}

pub struct Image2D {
    pub pixels: Arc<[Color]>,
    pub width: usize,
    pub height: usize,
    pub has_color: bool,
    pub has_alpha: bool,
}

pub struct Texture2D {
    pub image: Handle,
    pub combine: Combine,
    pub wrap_s: Wrap,
    pub wrap_t: Wrap,
}

pub struct Light {
    pub mode: LightMode,
    pub color: Color,
    pub intensity: f32,
    /// The constant, linear and quadratic attenuation.
    pub attenuation: Vec3,
}

pub enum LightMode {
    Ambient,
    Directional,
    Omni,
    Spot { cutoff_cos: f32, exponent: f32 },
}

pub struct Mesh {
    pub vertices: Handle,
    pub submeshes: Vec<Submesh>,
    pub morph_targets: Vec<MorphTarget>,
}

pub struct Submesh {
    pub indices: Handle,
    pub appearance: Handle,
}

pub struct MorphTarget {
    pub vertices: Handle,
    pub weight: f32,
}

pub struct Sprite3D {
    pub scaled: bool,
    pub image: Handle,
    pub appearance: Handle,
    pub crop_x: i32,
    pub crop_y: i32,
    pub crop_width: i32,
    pub crop_height: i32,
}

pub struct VertexArray {
    pub component_count: usize,
    pub values: Vec<i16>,
}

pub struct VertexBuffer {
    pub default_color: Color,
    pub positions: Coordinates,
    pub normals: Handle,
    pub colors: Handle,
    pub tex_coords: Vec<Coordinates>,
}

/// A vertex array with the scale and bias that map its integers to coordinates.
pub struct Coordinates {
    pub array: Handle,
    pub scale: f32,
    pub bias: Vec3,
}

pub struct World {
    pub children: Vec<Handle>,
    pub active_camera: Handle,
    pub background: Handle,
}

pub struct RayIntersection {
    pub ray: Ray,
    pub distance: f32,
    pub node: Handle,
    pub submesh: usize,
}

/// The objects of the engine by handle.
pub struct Scene {
    objects: BTreeMap<Handle, Object>,
    next: Handle,
}

impl Default for Scene {
    fn default() -> Self {
        let graphics = Graphics3D {
            width: 0,
            height: 0,
            viewport: Clip {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
        };
        let mut scene = Self {
            objects: BTreeMap::new(),
            next: Handle::GRAPHICS3D,
        };
        // The engine itself holds the Graphics3D object.
        scene.insert(Object {
            references: 1,
            ..Kind::Graphics3D(graphics).into()
        });
        scene
    }
}

impl Scene {
    pub fn insert(&mut self, object: Object) -> Handle {
        for reference in object.references() {
            self.add_reference(reference);
        }
        let handle = self.next;
        self.next = Handle(handle.0 + 1);
        self.objects.insert(handle, object);
        handle
    }

    /// Counts a handle that is given to the script.
    pub fn hold(&mut self, handle: Handle) {
        if let Some(object) = self.object_mut(handle) {
            object.script_handles += 1;
        }
    }

    /// Takes a handle back from the script and frees the object if that was the last use of it.
    pub fn release(&mut self, handle: Handle) {
        if let Some(object) = self.object_mut(handle) {
            object.script_handles = object.script_handles.saturating_sub(1);
        }
        self.free_unused(handle);
    }

    /// Updates the reference counts after an object that referred to `old` was changed to refer to `new`.
    pub fn replace_reference(&mut self, old: Handle, new: Handle) {
        self.add_reference(new);
        self.remove_reference(old);
        self.free_unused(old);
    }

    fn add_reference(&mut self, handle: Handle) {
        if let Some(object) = self.object_mut(handle) {
            object.references += 1;
        }
    }

    fn remove_reference(&mut self, handle: Handle) {
        if let Some(object) = self.object_mut(handle) {
            object.references = object.references.saturating_sub(1);
        }
    }

    /// Frees `root` and what only it refers to, unless something still uses it.
    fn free_unused(&mut self, root: Handle) {
        let mut stack = vec![root];
        while let Some(handle) = stack.pop() {
            let Some(object) = self.object(handle) else { continue };
            if object.script_handles != 0 || object.references != 0 {
                continue;
            }
            let references = object.references();
            self.objects.remove(&handle);
            for &reference in &references {
                self.remove_reference(reference);
            }
            stack.extend(references);
        }
    }

    pub fn object(&self, handle: Handle) -> Option<&Object> {
        self.objects.get(&handle)
    }

    pub fn object_mut(&mut self, handle: Handle) -> Option<&mut Object> {
        self.objects.get_mut(&handle)
    }

    pub fn kind(&self, handle: Handle) -> Option<&Kind> {
        Some(&self.object(handle)?.kind)
    }

    pub fn kind_mut(&mut self, handle: Handle) -> Option<&mut Kind> {
        Some(&mut self.object_mut(handle)?.kind)
    }

    pub fn node(&self, handle: Handle) -> Option<&Node> {
        self.object(handle)?.node.as_ref()
    }

    pub fn node_mut(&mut self, handle: Handle) -> Option<&mut Node> {
        self.object_mut(handle)?.node.as_mut()
    }

    pub fn transformable(&self, handle: Handle) -> Option<&Transformable> {
        self.object(handle)?.transformable.as_ref()
    }

    pub fn transformable_mut(&mut self, handle: Handle) -> Option<&mut Transformable> {
        self.object_mut(handle)?.transformable.as_mut()
    }

    pub fn children(&self, handle: Handle) -> &[Handle] {
        match self.kind(handle) {
            Some(Kind::Group { children } | Kind::World(World { children, .. })) => children,
            _ => &[],
        }
    }

    pub fn vertex_count(&self, buffer: Handle) -> Option<usize> {
        let Some(Kind::VertexBuffer(buffer)) = self.kind(buffer) else {
            return None;
        };
        let Some(Kind::VertexArray(positions)) = self.kind(buffer.positions.array) else {
            return None;
        };
        Some(positions.vectors().count())
    }

    /// The transform from the coordinates of `node` to those of `target`, or `None` when they are not connected or the
    /// transform cannot be inverted.
    pub fn transform_to(&self, node: Handle, target: Handle) -> Option<Mat4> {
        let mut node_to_ancestors = BTreeMap::new();
        let mut ancestor = node;
        let mut node_to_ancestor = Mat4::IDENTITY;
        while let Some(link) = self.node(ancestor) {
            node_to_ancestors.insert(ancestor, node_to_ancestor);
            node_to_ancestor = self.transformable(ancestor)?.composite() * node_to_ancestor;
            ancestor = link.parent;
        }
        let mut ancestor = target;
        let mut target_to_ancestor = Mat4::IDENTITY;
        while let Some(link) = self.node(ancestor) {
            if let Some(node_to_common) = node_to_ancestors.get(&ancestor) {
                return Some(target_to_ancestor.try_inverse()? * *node_to_common);
            }
            target_to_ancestor = self.transformable(ancestor)?.composite() * target_to_ancestor;
            ancestor = link.parent;
        }
        None
    }

    /// Applies the alignments of `root` and its descendants. A null reference stands for `root` itself.
    pub fn align(&mut self, root: Handle, reference: Handle) {
        let reference = if reference.is_null() { root } else { reference };
        let mut stack = vec![root];
        while let Some(handle) = stack.pop() {
            stack.extend(self.children(handle));
            let Some(orientation) = self.aligned_orientation(handle, reference) else {
                continue;
            };
            if let Some(transformable) = self.transformable_mut(handle) {
                transformable.orientation = orientation;
            }
        }
    }

    fn aligned_orientation(&self, handle: Handle, reference: Handle) -> Option<Quat> {
        let node = self.node(handle)?;
        if node.z_alignment.is_none() && node.y_alignment.is_none() {
            return None;
        }
        let mut rotation = Quat::IDENTITY;
        if let Some(alignment) = node.z_alignment {
            rotation = Quat::from_rotation_arc(Vec3::Z, self.alignment_direction(handle, alignment, reference)?);
        }
        let Some(alignment) = node.y_alignment else { return Some(rotation) };
        let direction = self.alignment_direction(handle, alignment, reference)?;
        if node.z_alignment.is_none() {
            return Some(Quat::from_rotation_arc(Vec3::Y, direction));
        }
        // The Z axis is aligned already, so Y may only turn about it.
        let local = rotation.inverse() * direction;
        Some(rotation * Quat::from_rotation_z(libm::atan2f(-local.x, local.y)))
    }

    /// The direction an axis of the node `handle` is aligned to, in the coordinates of its parent.
    fn alignment_direction(&self, handle: Handle, alignment: Alignment, reference: Handle) -> Option<Vec3> {
        let source = if alignment.reference.is_null() { reference } else { alignment.reference };
        let source_to_parent = self.transform_to(source, self.node(handle)?.parent)?;
        let direction = match alignment.target {
            AlignmentTarget::Origin => source_to_parent.w_axis.truncate() - self.transformable(handle)?.translation,
            AlignmentTarget::Axis(axis) => source_to_parent.transform_vector3(axis),
        };
        direction.try_normalize()
    }

    /// All objects reachable from `root`, itself first.
    pub fn reachable(&self, root: Handle) -> Vec<Handle> {
        let mut stack = vec![root];
        let mut visited = BTreeSet::new();
        let mut order = Vec::new();
        while let Some(handle) = stack.pop() {
            let Some(object) = self.object(handle) else { continue };
            if !visited.insert(handle) {
                continue;
            }
            order.push(handle);
            stack.extend(object.references());
        }
        order
    }
}

impl Object {
    fn references(&self) -> Vec<Handle> {
        let mut references = self.animation_tracks.clone();
        match &self.kind {
            Kind::AnimationTrack(track) => references.extend([track.sequence, track.controller]),
            Kind::Appearance(appearance) => {
                references.extend([appearance.compositing_mode, appearance.polygon_mode, appearance.material]);
                references.extend(&appearance.textures);
            }
            Kind::Group { children } => references.extend(children),
            Kind::Mesh(mesh) => {
                references.push(mesh.vertices);
                references.extend(mesh.submeshes.iter().flat_map(|submesh| [submesh.indices, submesh.appearance]));
                references.extend(mesh.morph_targets.iter().map(|target| target.vertices));
            }
            Kind::Sprite3D(sprite) => references.extend([sprite.image, sprite.appearance]),
            Kind::Texture2D(texture) => references.push(texture.image),
            Kind::VertexBuffer(buffer) => {
                references.extend([buffer.positions.array, buffer.normals, buffer.colors]);
                references.extend(buffer.tex_coords.iter().map(|coordinates| coordinates.array));
            }
            Kind::World(world) => {
                references.extend([world.active_camera, world.background]);
                references.extend(&world.children);
            }
            _ => {}
        }
        references
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use glam::Vec3;

    use super::{Alignment, AlignmentTarget, Handle, Kind, Node, Object, Scene, Transformable};

    fn add_node(scene: &mut Scene, parent: Handle, translation: Vec3) -> Handle {
        scene.insert(Object {
            transformable: Some(Transformable {
                translation,
                ..Default::default()
            }),
            node: Some(Node {
                parent,
                rendering: true,
                picking: true,
                alpha: 1.0,
                scope: -1,
                z_alignment: None,
                y_alignment: None,
            }),
            ..Kind::Group { children: vec![] }.into()
        })
    }

    #[test]
    fn align_to_a_null_reference_uses_the_axes_of_the_node_itself() {
        let mut scene = Scene::default();
        let root = add_node(&mut scene, Handle::NULL, Vec3::ZERO);
        let target = add_node(&mut scene, root, Vec3::new(5.0, 2.0, 3.0));
        let aligned = add_node(&mut scene, root, Vec3::new(1.0, 2.0, 3.0));
        let node = scene.node_mut(aligned).unwrap();
        node.z_alignment = Some(Alignment {
            reference: target,
            target: AlignmentTarget::Origin,
        });
        node.y_alignment = Some(Alignment {
            reference: Handle::NULL,
            target: AlignmentTarget::Axis(Vec3::Z),
        });

        scene.align(aligned, Handle::NULL);

        let to_root = scene.transform_to(aligned, root).unwrap();
        assert!(to_root.transform_vector3(Vec3::Z).abs_diff_eq(Vec3::X, 1e-5));
        assert!(to_root.transform_vector3(Vec3::Y).abs_diff_eq(Vec3::Z, 1e-5));
    }
}
