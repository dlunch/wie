use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec,
    vec::Vec,
};

use glam::{Mat4, Vec3, Vec4};
use wie_backend::{
    canvas::{ArgbPixel, Color, PixelType},
    render::{
        fragment::{BlendFactor, Cull},
        lighting::Material,
        texture::{Combine, Wrap},
    },
};
use wie_m3g_core::{
    image::PixelFormat,
    projection::{Projection, ProjectionParams},
    reader::{Invalid, ObjectType, Reader},
};

use super::scene::{
    Alignment, AlignmentTarget, AnimationController, AnimationTrack, Appearance, Background, CompositingMode, Coordinates, Handle, Image2D, Kind,
    Light, LightMode, Mesh, MorphTarget, Node, Object, PolygonMode, Property, Scene, Sprite3D, Submesh, Texture2D, Transformable, VertexArray,
    VertexBuffer, World,
};

type Result<T> = core::result::Result<T, Invalid>;

// JSR-184 constants stored in the file.
const BLEND_ALPHA: i32 = 64;
const BLEND_ALPHA_ADD: i32 = 65;
const BLEND_MODULATE: i32 = 66;
const BLEND_MODULATE_X2: i32 = 67;
const BLEND_REPLACE: i32 = 68;

const LIGHT_AMBIENT: i32 = 128;
const LIGHT_DIRECTIONAL: i32 = 129;
const LIGHT_OMNI: i32 = 130;
const LIGHT_SPOT: i32 = 131;

const ALIGN_NONE: i32 = 144;
const ALIGN_ORIGIN: i32 = 145;
const ALIGN_X_AXIS: i32 = 146;
const ALIGN_Y_AXIS: i32 = 147;
const ALIGN_Z_AXIS: i32 = 148;

const CULL_BACK: i32 = 160;
const CULL_FRONT: i32 = 161;
const CULL_NONE: i32 = 162;

const SHADE_FLAT: i32 = 164;
const SHADE_SMOOTH: i32 = 165;

const WINDING_CCW: i32 = 168;
const WINDING_CW: i32 = 169;

const FUNC_ADD: i32 = 224;
const FUNC_BLEND: i32 = 225;
const FUNC_DECAL: i32 = 226;
const FUNC_MODULATE: i32 = 227;
const FUNC_REPLACE: i32 = 228;

const WRAP_CLAMP: i32 = 240;
const WRAP_REPEAT: i32 = 241;

/// Adds the objects of an M3G file to `scene` and returns the ones no other object of the file refers to.
pub fn load(scene: &mut Scene, data: &[u8]) -> Result<Vec<Handle>> {
    let (mut file, _) = Reader::header(data)?;
    let mut loader = Loader {
        scene,
        // Index 0 is the null reference and index 1 the file header.
        handles: vec![Handle::NULL; 2],
        referenced: BTreeSet::new(),
    };
    while !file.0.is_empty() {
        let section = file.section()?;
        let mut records = Reader(&section);
        while !records.0.is_empty() {
            let object_type = ObjectType::from(records.byte()?);
            let handle = loader.object(object_type, &mut Reader(records.bytes()?))?;
            loader.handles.push(handle);
        }
    }
    let Loader { mut handles, referenced, .. } = loader;
    handles.retain(|handle| !handle.is_null() && !referenced.contains(handle));
    Ok(handles)
}

/// Warns about a code the format does not define and continues with `fallback`.
fn unknown_code<T>(enumeration: &str, code: i32, fallback: T) -> T {
    tracing::warn!("Unknown M3G {enumeration} {code}");
    fallback
}

struct Loader<'a> {
    scene: &'a mut Scene,
    /// The handles of the file's objects by index, null for unsupported ones.
    handles: Vec<Handle>,
    referenced: BTreeSet<Handle>,
}

impl Loader<'_> {
    fn object(&mut self, object_type: ObjectType, input: &mut Reader<'_>) -> Result<Handle> {
        if let ObjectType::Header | ObjectType::ExternalReference | ObjectType::Fog | ObjectType::SkinnedMesh | ObjectType::Unknown(_) = object_type {
            tracing::warn!("Skipping unsupported M3G object {object_type:?} at index {}", self.handles.len());
            return Ok(Handle::NULL);
        }

        let user_id = input.uint()? as i32;
        let animation_tracks = self.references(input)?;
        let mut user_parameters = BTreeMap::new();
        for _ in 0..input.uint()? {
            user_parameters.insert(input.uint()? as i32, input.bytes()?.to_vec());
        }
        let is_node = matches!(
            object_type,
            ObjectType::Camera
                | ObjectType::Group
                | ObjectType::Light
                | ObjectType::Mesh
                | ObjectType::MorphingMesh
                | ObjectType::Sprite3D
                | ObjectType::World
        );
        let transformable = if is_node || object_type == ObjectType::Texture2D {
            Some(Self::transformable(input)?)
        } else {
            None
        };
        let node = if is_node { Some(self.node(input)?) } else { None };
        let kind = match object_type {
            ObjectType::AnimationController => Self::animation_controller(input)?,
            ObjectType::AnimationTrack => self.animation_track(input)?,
            ObjectType::Appearance => self.appearance(input)?,
            ObjectType::Background => self.background(input)?,
            ObjectType::Camera => Self::camera(input)?,
            ObjectType::CompositingMode => Self::compositing_mode(input)?,
            ObjectType::PolygonMode => Self::polygon_mode(input)?,
            ObjectType::Group => Kind::Group {
                children: self.references(input)?,
            },
            ObjectType::Image2D => Self::image(input)?,
            ObjectType::TriangleStripArray => Kind::TriangleStripArray(input.triangle_strips()?.triangles()),
            ObjectType::Light => Self::light(input)?,
            ObjectType::Material => Self::material(input)?,
            ObjectType::Mesh => self.mesh(input, false)?,
            ObjectType::MorphingMesh => self.mesh(input, true)?,
            ObjectType::Texture2D => self.texture(input)?,
            ObjectType::Sprite3D => self.sprite(input)?,
            ObjectType::KeyframeSequence => Self::keyframe_sequence(input)?,
            ObjectType::VertexArray => Self::vertex_array(input)?,
            ObjectType::VertexBuffer => self.vertex_buffer(input)?,
            ObjectType::World => Kind::World(World {
                children: self.references(input)?,
                active_camera: self.reference(input)?,
                background: self.reference(input)?,
            }),
            _ => return Ok(Handle::NULL),
        };
        let handle = self.scene.insert(Object {
            user_id,
            user_parameters,
            animation_tracks,
            transformable,
            node,
            ..kind.into()
        });
        for child in self.scene.children(handle).to_vec() {
            if let Some(node) = self.scene.node_mut(child) {
                node.parent = handle;
            }
        }
        Ok(handle)
    }

    fn reference(&mut self, input: &mut Reader<'_>) -> Result<Handle> {
        let handle = *self.handles.get(input.uint()?).ok_or(Invalid)?;
        self.referenced.insert(handle);
        Ok(handle)
    }

    fn references(&mut self, input: &mut Reader<'_>) -> Result<Vec<Handle>> {
        let count = input.uint()?;
        (0..count).map(|_| self.reference(input)).collect()
    }

    fn transformable(input: &mut Reader<'_>) -> Result<Transformable> {
        let mut transformable = Transformable::default();
        if input.boolean()? {
            transformable.translation = Self::vector(input)?;
            transformable.scale = Self::vector(input)?;
            transformable.orientation = Transformable::rotation([input.float()?, input.float()?, input.float()?, input.float()?]);
        }
        if input.boolean()? {
            transformable.matrix = Self::matrix(input)?;
        }
        Ok(transformable)
    }

    fn node(&mut self, input: &mut Reader<'_>) -> Result<Node> {
        let mut node = Node {
            parent: Handle::NULL,
            rendering: input.boolean()?,
            picking: input.boolean()?,
            alpha: input.byte()? as f32 / 255.0,
            scope: input.uint()? as i32,
            z_alignment: None,
            y_alignment: None,
        };
        if input.boolean()? {
            let z_target = input.byte()?;
            let y_target = input.byte()?;
            node.z_alignment = self.alignment(z_target, input)?;
            node.y_alignment = self.alignment(y_target, input)?;
        }
        Ok(node)
    }

    fn alignment(&mut self, target: i32, input: &mut Reader<'_>) -> Result<Option<Alignment>> {
        let reference = self.reference(input)?;
        let target = match target {
            ALIGN_NONE => return Ok(None),
            ALIGN_ORIGIN => AlignmentTarget::Origin,
            ALIGN_X_AXIS => AlignmentTarget::Axis(Vec3::X),
            ALIGN_Y_AXIS => AlignmentTarget::Axis(Vec3::Y),
            ALIGN_Z_AXIS => AlignmentTarget::Axis(Vec3::Z),
            code => return Ok(unknown_code("alignment target", code, None)),
        };
        Ok(Some(Alignment { reference, target }))
    }

    fn animation_controller(input: &mut Reader<'_>) -> Result<Kind> {
        Ok(Kind::AnimationController(AnimationController {
            speed: input.float()?,
            weight: input.float()?,
            active_start: input.uint()? as i32,
            active_end: input.uint()? as i32,
            reference_position: input.float()?,
            reference_world_time: input.uint()? as i32,
        }))
    }

    fn animation_track(&mut self, input: &mut Reader<'_>) -> Result<Kind> {
        Ok(Kind::AnimationTrack(AnimationTrack {
            sequence: self.reference(input)?,
            controller: self.reference(input)?,
            property: Property::from(input.uint()? as i32),
        }))
    }

    fn appearance(&mut self, input: &mut Reader<'_>) -> Result<Kind> {
        let layer = input.byte()? as i8;
        let compositing_mode = self.reference(input)?;
        self.reference(input)?; // Fog
        Ok(Kind::Appearance(Appearance {
            layer,
            compositing_mode,
            polygon_mode: self.reference(input)?,
            material: self.reference(input)?,
            textures: self.references(input)?,
        }))
    }

    fn background(&mut self, input: &mut Reader<'_>) -> Result<Kind> {
        let color = Self::rgba(input)?;
        if !self.reference(input)?.is_null() {
            tracing::warn!("Skipping unsupported M3G background image");
        }
        // The image modes and the crop apply to the image.
        input.take::<{ 2 + 4 * size_of::<i32>() }>()?;
        Ok(Kind::Background(Background {
            color,
            depth_clear: input.boolean()?,
            color_clear: input.boolean()?,
        }))
    }

    fn camera(input: &mut Reader<'_>) -> Result<Kind> {
        let projection_type = input.byte()?;
        if projection_type == Projection::GENERIC {
            return Ok(Kind::Camera(Projection::Generic(Self::matrix(input)?)));
        }
        let params = ProjectionParams {
            fov_y_or_height: input.float()?,
            aspect_ratio: input.float()?,
            near: input.float()?,
            far: input.float()?,
        };
        Ok(Kind::Camera(match projection_type {
            Projection::PARALLEL => Projection::Parallel(params),
            Projection::PERSPECTIVE => Projection::Perspective(params),
            code => unknown_code("projection type", code, Projection::Perspective(params)),
        }))
    }

    fn compositing_mode(input: &mut Reader<'_>) -> Result<Kind> {
        Ok(Kind::CompositingMode(CompositingMode {
            depth_test: input.boolean()?,
            depth_write: input.boolean()?,
            color_write: input.boolean()?,
            alpha_write: input.boolean()?,
            blend: match input.byte()? {
                BLEND_ALPHA => (BlendFactor::SourceAlpha, BlendFactor::OneMinusSourceAlpha),
                BLEND_ALPHA_ADD => (BlendFactor::SourceAlpha, BlendFactor::One),
                BLEND_MODULATE => (BlendFactor::DestinationColor, BlendFactor::Zero),
                BLEND_MODULATE_X2 => (BlendFactor::DestinationColor, BlendFactor::SourceColor),
                BLEND_REPLACE => (BlendFactor::One, BlendFactor::Zero),
                code => unknown_code("blend mode", code, (BlendFactor::One, BlendFactor::Zero)),
            },
            alpha_threshold: input.byte()? as f32 / 255.0,
            depth_offset_factor: input.float()?,
            depth_offset_units: input.float()?,
        }))
    }

    fn polygon_mode(input: &mut Reader<'_>) -> Result<Kind> {
        let mode = PolygonMode {
            cull: match input.byte()? {
                CULL_BACK => Cull::Back,
                CULL_FRONT => Cull::Front,
                CULL_NONE => Cull::None,
                code => unknown_code("culling mode", code, Cull::Back),
            },
            flat: match input.byte()? {
                SHADE_FLAT => true,
                SHADE_SMOOTH => false,
                code => unknown_code("shading mode", code, false),
            },
            clockwise: match input.byte()? {
                WINDING_CCW => false,
                WINDING_CW => true,
                code => unknown_code("winding", code, false),
            },
            two_sided: input.boolean()?,
            local_viewer: input.boolean()?,
        };
        input.boolean()?; // Perspective correction is always on.
        Ok(Kind::PolygonMode(mode))
    }

    fn image(input: &mut Reader<'_>) -> Result<Kind> {
        let format = PixelFormat::try_from(input.byte()?)?;
        let mutable = input.boolean()?;
        let width = input.uint()?;
        let height = input.uint()?;
        let pixels = if mutable {
            vec![ArgbPixel::to_color(0xffffffff); width.checked_mul(height).ok_or(Invalid)?]
        } else {
            let palette = input.bytes()?;
            let pixels = format.decode(width as i32, height as i32, input.bytes()?, (!palette.is_empty()).then_some(palette));
            pixels.ok_or(Invalid)?.into_iter().map(|argb| ArgbPixel::to_color(argb as u32)).collect()
        };
        Ok(Kind::Image2D(Image2D {
            pixels: pixels.into(),
            width,
            height,
            has_color: !matches!(format, PixelFormat::Alpha),
            has_alpha: matches!(format, PixelFormat::Alpha | PixelFormat::LuminanceAlpha | PixelFormat::Rgba),
        }))
    }

    fn light(input: &mut Reader<'_>) -> Result<Kind> {
        let attenuation = Self::vector(input)?;
        let color = ArgbPixel::to_color(input.rgb()? as u32);
        let mode = input.byte()?;
        let intensity = input.float()?;
        let spot_angle_degrees = input.float()?;
        let exponent = input.float()?;
        Ok(Kind::Light(Light {
            mode: match mode {
                LIGHT_AMBIENT => LightMode::Ambient,
                LIGHT_DIRECTIONAL => LightMode::Directional,
                LIGHT_OMNI => LightMode::Omni,
                LIGHT_SPOT => LightMode::Spot {
                    cutoff_cos: libm::cosf(spot_angle_degrees.to_radians()).max(0.0),
                    exponent,
                },
                code => unknown_code("light mode", code, LightMode::Omni),
            },
            color,
            intensity,
            attenuation,
        }))
    }

    fn material(input: &mut Reader<'_>) -> Result<Kind> {
        Ok(Kind::Material(Material {
            ambient: Self::rgb_vector(input)?,
            diffuse: Self::rgba(input)?.into(),
            emissive: Self::rgb_vector(input)?,
            specular: Self::rgb_vector(input)?,
            shininess: input.float()?,
            track_color: input.boolean()?,
        }))
    }

    fn mesh(&mut self, input: &mut Reader<'_>, morphing: bool) -> Result<Kind> {
        let vertices = self.reference(input)?;
        let vertex_count = self.scene.vertex_count(vertices).ok_or(Invalid)?;
        let mut submeshes = Vec::new();
        for _ in 0..input.uint()? {
            let indices = self.reference(input)?;
            if let Some(Kind::TriangleStripArray(triangles)) = self.scene.kind(indices)
                && triangles.iter().flatten().any(|&index| index >= vertex_count)
            {
                return Err(Invalid);
            }
            let appearance = self.reference(input)?;
            submeshes.push(Submesh { indices, appearance });
        }
        let mut morph_targets = Vec::new();
        if morphing {
            for _ in 0..input.uint()? {
                morph_targets.push(MorphTarget {
                    vertices: self.reference(input)?,
                    weight: input.float()?,
                });
            }
        }
        Ok(Kind::Mesh(Mesh {
            vertices,
            submeshes,
            morph_targets,
        }))
    }

    fn texture(&mut self, input: &mut Reader<'_>) -> Result<Kind> {
        let image = self.reference(input)?;
        let blend_color = Self::rgb_vector(input)?;
        let combine = match input.byte()? {
            FUNC_ADD => Combine::Add,
            FUNC_BLEND => Combine::Blend(blend_color),
            FUNC_DECAL => Combine::Decal,
            FUNC_MODULATE => Combine::Modulate,
            FUNC_REPLACE => Combine::Replace,
            code => unknown_code("texture function", code, Combine::Modulate),
        };
        let wrap = |mode| match mode {
            WRAP_CLAMP => Wrap::Clamp,
            WRAP_REPEAT => Wrap::Repeat,
            code => unknown_code("texture wrapping", code, Wrap::Repeat),
        };
        Ok(Kind::Texture2D(Texture2D {
            image,
            combine,
            wrap_s: wrap(input.byte()?),
            wrap_t: wrap(input.byte()?),
        }))
    }

    fn sprite(&mut self, input: &mut Reader<'_>) -> Result<Kind> {
        let image = self.reference(input)?;
        let appearance = self.reference(input)?;
        Ok(Kind::Sprite3D(Sprite3D {
            scaled: input.boolean()?,
            image,
            appearance,
            crop_x: input.uint()? as i32,
            crop_y: input.uint()? as i32,
            crop_width: input.uint()? as i32,
            crop_height: input.uint()? as i32,
        }))
    }

    fn keyframe_sequence(input: &mut Reader<'_>) -> Result<Kind> {
        let mut keyframes = input.keyframes()?;
        keyframes.restrict_to_valid_range();
        Ok(Kind::KeyframeSequence(keyframes))
    }

    fn vertex_array(input: &mut Reader<'_>) -> Result<Kind> {
        let component_bytes = input.byte()?;
        let component_count = input.byte()?;
        if !(2..=4).contains(&component_count) {
            return Err(Invalid);
        }
        let encoding = input.byte()?;
        let vertex_count = u16::from_le_bytes(input.take()?);
        Ok(Kind::VertexArray(VertexArray {
            component_count: component_count as usize,
            values: input.vertices(component_bytes, component_count, vertex_count.into(), encoding)?,
        }))
    }

    fn vertex_buffer(&mut self, input: &mut Reader<'_>) -> Result<Kind> {
        let default_color = Self::rgba(input)?;
        let positions = self.coordinates(input)?;
        let normals = self.reference(input)?;
        let colors = self.reference(input)?;
        let mut tex_coords = Vec::new();
        for _ in 0..input.uint()? {
            tex_coords.push(self.coordinates(input)?);
        }
        Ok(Kind::VertexBuffer(VertexBuffer {
            default_color,
            positions,
            normals,
            colors,
            tex_coords,
        }))
    }

    fn coordinates(&mut self, input: &mut Reader<'_>) -> Result<Coordinates> {
        let array = self.reference(input)?;
        let mut bias = Self::vector(input)?;
        // Some exporters fill all three bias slots even for two-component coordinates.
        if let Some(Kind::VertexArray(VertexArray { component_count: 2, .. })) = self.scene.kind(array) {
            bias.z = 0.0;
        }
        Ok(Coordinates {
            array,
            bias,
            scale: input.float()?,
        })
    }

    fn vector(input: &mut Reader<'_>) -> Result<Vec3> {
        Ok(Vec3::new(input.float()?, input.float()?, input.float()?))
    }

    fn matrix(input: &mut Reader<'_>) -> Result<Mat4> {
        Ok(Mat4::from_cols_array(&input.matrix()?).transpose())
    }

    fn rgba(input: &mut Reader<'_>) -> Result<Color> {
        Ok(ArgbPixel::to_color(input.rgba()? as u32))
    }

    fn rgb_vector(input: &mut Reader<'_>) -> Result<Vec3> {
        Ok(Vec4::from(ArgbPixel::to_color(input.rgb()? as u32)).truncate())
    }
}
