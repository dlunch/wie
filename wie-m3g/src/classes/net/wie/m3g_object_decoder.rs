use alloc::{sync::Arc, vec::Vec};

use jvm::{Array, ClassInstance, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object as JavaObject;

use wie_jvm_support::WieJvmContext;

use crate::{
    classes::javax::microedition::m3g::{Camera, Fog, Image2D, Material, Object3D},
    m3g_reader::{ObjectType, Reader},
};

use super::m3g_decoder::{DecodeError, DecodeError::Invalid, M3GDecoder, Result};

type Object = ClassInstanceRef<Object3D>;

enum IndexEncoding {
    Start32,
    Start8,
    Start16,
    Explicit32,
    Explicit8,
    Explicit16,
}

impl TryFrom<i32> for IndexEncoding {
    type Error = DecodeError;

    fn try_from(value: i32) -> Result<Self> {
        match value {
            0 => Ok(Self::Start32),
            1 => Ok(Self::Start8),
            2 => Ok(Self::Start16),
            128 => Ok(Self::Explicit32),
            129 => Ok(Self::Explicit8),
            130 => Ok(Self::Explicit16),
            _ => Err(Invalid),
        }
    }
}

enum KeyframeEncoding {
    Float,
    Byte,
    Short,
}

impl TryFrom<i32> for KeyframeEncoding {
    type Error = DecodeError;

    fn try_from(value: i32) -> Result<Self> {
        match value {
            0 => Ok(Self::Float),
            1 => Ok(Self::Byte),
            2 => Ok(Self::Short),
            _ => Err(Invalid),
        }
    }
}

/// The M3G superclass whose serialized fields precede an object's own fields.
enum Inherits {
    Object3D,
    Transformable,
    Node,
}

struct Object3DFields {
    user_id: i32,
    animation_tracks: Vec<Object>,
    user_parameters: Option<Arc<dyn ClassInstance>>,
}

struct TransformableFields {
    components: Option<TransformComponents>,
    transform: Option<[f32; 16]>,
}

struct TransformComponents {
    translation: (f32, f32, f32),
    scale: (f32, f32, f32),
    orientation: (f32, f32, f32, f32),
}

struct NodeFields {
    rendering_enable: bool,
    picking_enable: bool,
    alpha_factor: f32,
    scope: i32,
    alignment: Option<NodeAlignment>,
}

struct NodeAlignment {
    z_reference: Object,
    z_target: i32,
    y_reference: Object,
    y_target: i32,
}

// class net.wie.M3GObjectDecoder
#[java_class(name = "net/wie/M3GObjectDecoder", public)]
pub struct M3GObjectDecoder {
    #[field(private)]
    objects: ClassInstanceRef<Array<Object3D>>,
    #[field(private)]
    referenced: ClassInstanceRef<Array<bool>>,
}

#[java_methods]
impl M3GObjectDecoder {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, objects: ClassInstanceRef<Array<Object3D>>) -> JvmResult<()> {
        tracing::debug!("net.wie.M3GObjectDecoder::<init>({this:?}, {objects:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let referenced = jvm.instantiate_array("Z", jvm.array_length(&objects).await?).await?;
        Self::store(jvm, &this, objects, referenced.into()).await
    }

    #[method(public)]
    async fn decode_section(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, data: ClassInstanceRef<Array<i8>>) -> JvmResult<()> {
        tracing::debug!("net.wie.M3GObjectDecoder::decodeSection({this:?}, {data:?})");

        let result = Self::read_section(jvm, &this, &data).await;
        M3GDecoder::finish(jvm, result).await
    }

    async fn read_section(jvm: &Jvm, this: &ClassInstanceRef<Self>, data: &ClassInstanceRef<Array<i8>>) -> Result<()> {
        let bytes = M3GDecoder::bytes(data, 0)?;
        let mut entries = Self::entries(jvm, this).await?;
        let mut records = Reader(&bytes);
        while !records.0.is_empty() {
            let object = Self::record(jvm, &mut entries, &mut records).await?;
            entries.push((object, false));
        }
        let objects = jvm.instantiate_array("Ljavax/microedition/m3g/Object3D;", entries.len()).await?;
        let referenced = jvm.instantiate_array("Z", entries.len()).await?;
        jvm.store_array(&referenced, 0, entries.iter().map(|(_, used)| *used)).await?;
        jvm.store_array(&objects, 0, entries.into_iter().map(|(object, _)| object)).await?;
        Self::store(jvm, this, objects.into(), referenced.into()).await?;
        Ok(())
    }

    async fn store(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        objects: ClassInstanceRef<Array<Object3D>>,
        referenced: ClassInstanceRef<Array<bool>>,
    ) -> JvmResult<()> {
        jvm.put_field(this, "net/wie/M3GObjectDecoder", "objects", "[Ljavax/microedition/m3g/Object3D;", objects)
            .await?;
        jvm.put_field(this, "net/wie/M3GObjectDecoder", "referenced", "[Z", referenced).await
    }

    #[method(public)]
    async fn get_roots(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Array<Object3D>>> {
        tracing::debug!("net.wie.M3GObjectDecoder::getRoots({this:?})");

        let entries = Self::entries(jvm, &this).await?;
        if entries.len() == 2 {
            return Err(jvm.exception("java/io/IOException", "Cannot load M3G or PNG resource").await);
        }
        let roots: Vec<_> = entries
            .into_iter()
            .filter_map(|(object, used)| (!used && !object.is_null()).then_some(object))
            .collect();
        let array = jvm.instantiate_array("Ljavax/microedition/m3g/Object3D;", roots.len()).await?;
        jvm.store_array(&array, 0, roots).await?;
        Ok(array.into())
    }

    async fn entries(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Vec<(Object, bool)>> {
        let objects: ClassInstanceRef<Array<Object3D>> = jvm
            .get_field(this, "net/wie/M3GObjectDecoder", "objects", "[Ljavax/microedition/m3g/Object3D;")
            .await?;
        let referenced: ClassInstanceRef<Array<bool>> = jvm.get_field(this, "net/wie/M3GObjectDecoder", "referenced", "[Z").await?;
        let count = jvm.array_length(&objects).await?;
        let values = jvm.load_array(&objects, 0, count).await?;
        let used = jvm.load_array(&referenced, 0, count).await?;
        Ok(values.into_iter().zip(used).collect())
    }

    async fn sequence(jvm: &Jvm, input: &mut Reader<'_>) -> Result<Arc<dyn ClassInstance>> {
        let interpolation = input.byte()?;
        let repeat = input.byte()?;
        let encoding = KeyframeEncoding::try_from(input.byte()?)?;
        let duration = input.uint()? as i32;
        let range = (input.uint()? as i32, input.uint()? as i32);
        let size = input.uint()?;
        let count = input.uint()?;
        let width = match encoding {
            KeyframeEncoding::Float => 4,
            KeyframeEncoding::Byte => 1,
            KeyframeEncoding::Short => 2,
        };
        // Check the record bounds before allocating the Java keyframe arrays.
        if count == 0 || size > input.0.len() / count / width {
            return Err(Invalid);
        }
        let sequence = jvm
            .new_class(
                "javax/microedition/m3g/KeyframeSequence",
                "(III)V",
                (count as i32, size as i32, interpolation),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&sequence, "javax/microedition/m3g/KeyframeSequence", "setRepeatMode", "(I)V", (repeat,))
            .await?;
        let _: () = jvm
            .invoke_virtual(&sequence, "javax/microedition/m3g/KeyframeSequence", "setDuration", "(I)V", (duration,))
            .await?;
        let _: () = jvm
            .invoke_virtual(&sequence, "javax/microedition/m3g/KeyframeSequence", "setValidRange", "(II)V", range)
            .await?;
        let mut bias = Vec::new();
        let mut scale = Vec::new();
        if !matches!(encoding, KeyframeEncoding::Float) {
            for _ in 0..size {
                bias.push(input.float()?);
            }
            for _ in 0..size {
                scale.push(input.float()?);
            }
        }
        let vector = jvm.instantiate_array("F", size).await?;
        for i in 0..count {
            let time = input.uint()? as i32;
            let mut values = Vec::with_capacity(size);
            for k in 0..size {
                values.push(match encoding {
                    KeyframeEncoding::Float => input.float()?,
                    KeyframeEncoding::Byte => bias[k] + scale[k] * (input.byte()? as f32 / 255.0),
                    KeyframeEncoding::Short => bias[k] + scale[k] * (u16::from_le_bytes(input.take()?) as f32 / 65535.0),
                });
            }
            jvm.store_array(&vector, 0, values).await?;
            let _: () = jvm
                .invoke_virtual(
                    &sequence,
                    "javax/microedition/m3g/KeyframeSequence",
                    "setKeyframe",
                    "(II[F)V",
                    (i as i32, time, vector.clone()),
                )
                .await?;
        }
        Ok(sequence)
    }

    async fn strip(jvm: &Jvm, input: &mut Reader<'_>) -> Result<Arc<dyn ClassInstance>> {
        let encoding = IndexEncoding::try_from(input.byte()?)?;
        let explicit = matches!(encoding, IndexEncoding::Explicit32 | IndexEncoding::Explicit8 | IndexEncoding::Explicit16);
        // Implicit encodings store only the first index of consecutive strips.
        let index_count = if explicit { input.uint()? } else { 1 };
        let mut indices = Vec::new();
        for _ in 0..index_count {
            indices.push(match encoding {
                IndexEncoding::Start32 | IndexEncoding::Explicit32 => input.uint()? as i32,
                IndexEncoding::Start8 | IndexEncoding::Explicit8 => input.byte()?,
                IndexEncoding::Start16 | IndexEncoding::Explicit16 => u16::from_le_bytes(input.take()?) as i32,
            });
        }
        let mut lengths = Vec::new();
        for _ in 0..input.uint()? {
            lengths.push(input.uint()? as i32);
        }
        if !explicit {
            let start = indices[0] as i64;
            let end = start + lengths.iter().map(|&length| length as i64).sum::<i64>();
            // Reject invalid ranges before expanding them into an index array.
            if start < 0 || end > 65536 || lengths.iter().any(|&length| length < 3) {
                return Err(Invalid);
            }
            indices = (start as i32..end as i32).collect();
        }
        let values = jvm.instantiate_array("I", indices.len()).await?;
        jvm.store_array(&values, 0, indices).await?;
        let strips = jvm.instantiate_array("I", lengths.len()).await?;
        jvm.store_array(&strips, 0, lengths).await?;
        Ok(jvm
            .new_class("javax/microedition/m3g/TriangleStripArray", "([I[I)V", (values, strips))
            .await?)
    }

    async fn image(jvm: &Jvm, input: &mut Reader<'_>) -> Result<Arc<dyn ClassInstance>> {
        let format = input.byte()?;
        let mutable = input.boolean()?;
        let width = input.uint()? as i32;
        let height = input.uint()? as i32;
        if mutable {
            return Ok(jvm.new_class("javax/microedition/m3g/Image2D", "(III)V", (format, width, height)).await?);
        }
        let palette = input.bytes()?;
        let pixels = input.bytes()?;
        let colors = Image2D::decode(format, width, height, pixels, (!palette.is_empty()).then_some(palette)).ok_or(Invalid)?;
        Ok(Image2D::from_pixels(jvm, format, width, height, colors).await?)
    }

    fn reference(jvm: &Jvm, entries: &mut [(Object, bool)], input: &mut Reader<'_>, class: &str) -> Result<Object> {
        let index = input.uint()?;
        // Index 1 is the file header, which cannot be referenced.
        if index == 1 {
            return Err(Invalid);
        }
        let (object, used) = entries.get_mut(index).ok_or(Invalid)?;
        if let Some(instance) = object.instance.as_deref()
            && !jvm.is_instance(instance, class)
        {
            return Err(Invalid);
        }
        *used = true;
        Ok(object.clone())
    }

    async fn transform(jvm: &Jvm, matrix: [f32; 16]) -> Result<Arc<dyn ClassInstance>> {
        let transform = jvm.new_class("javax/microedition/m3g/Transform", "()V", ()).await?;
        let values = jvm.instantiate_array("F", 16).await?;
        jvm.store_array(&values, 0, matrix).await?;
        let _: () = jvm
            .invoke_virtual(&transform, "javax/microedition/m3g/Transform", "set", "([F)V", (values,))
            .await?;
        Ok(transform)
    }

    async fn parameters(jvm: &Jvm, input: &mut Reader<'_>, count: usize) -> Result<Arc<dyn ClassInstance>> {
        let table = jvm.new_class("java/util/Hashtable", "()V", ()).await?;
        for _ in 0..count {
            let key = jvm.new_class("java/lang/Integer", "(I)V", (input.uint()? as i32,)).await?;
            let data = input.bytes()?;
            let value = jvm.instantiate_array("B", data.len()).await?;
            jvm.store_array(&value, 0, data.iter().map(|&byte| byte as i8)).await?;
            let previous: ClassInstanceRef<JavaObject> = jvm
                .invoke_virtual(
                    &table,
                    "java/util/Hashtable",
                    "put",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                    (key, value),
                )
                .await?;
            if !previous.is_null() {
                return Err(Invalid);
            }
        }
        Ok(table)
    }

    async fn record(jvm: &Jvm, entries: &mut [(Object, bool)], records: &mut Reader<'_>) -> Result<Object> {
        let tag = ObjectType::from(records.byte()?);
        let input = &mut Reader(records.bytes()?);
        let (class, inherits) = match tag {
            ObjectType::AnimationController => ("javax/microedition/m3g/AnimationController", Inherits::Object3D),
            ObjectType::AnimationTrack => ("javax/microedition/m3g/AnimationTrack", Inherits::Object3D),
            ObjectType::Appearance => ("javax/microedition/m3g/Appearance", Inherits::Object3D),
            ObjectType::Background => ("javax/microedition/m3g/Background", Inherits::Object3D),
            ObjectType::Camera => ("javax/microedition/m3g/Camera", Inherits::Node),
            ObjectType::CompositingMode => ("javax/microedition/m3g/CompositingMode", Inherits::Object3D),
            ObjectType::Fog => ("javax/microedition/m3g/Fog", Inherits::Object3D),
            ObjectType::PolygonMode => ("javax/microedition/m3g/PolygonMode", Inherits::Object3D),
            ObjectType::Group => ("javax/microedition/m3g/Group", Inherits::Node),
            ObjectType::Image2D => ("javax/microedition/m3g/Image2D", Inherits::Object3D),
            ObjectType::TriangleStripArray => ("javax/microedition/m3g/TriangleStripArray", Inherits::Object3D),
            ObjectType::Light => ("javax/microedition/m3g/Light", Inherits::Node),
            ObjectType::Material => ("javax/microedition/m3g/Material", Inherits::Object3D),
            ObjectType::Mesh => ("javax/microedition/m3g/Mesh", Inherits::Node),
            ObjectType::MorphingMesh => ("javax/microedition/m3g/MorphingMesh", Inherits::Node),
            ObjectType::SkinnedMesh => ("javax/microedition/m3g/SkinnedMesh", Inherits::Node),
            ObjectType::Texture2D => ("javax/microedition/m3g/Texture2D", Inherits::Transformable),
            ObjectType::Sprite3D => ("javax/microedition/m3g/Sprite3D", Inherits::Node),
            ObjectType::KeyframeSequence => ("javax/microedition/m3g/KeyframeSequence", Inherits::Object3D),
            ObjectType::VertexArray => ("javax/microedition/m3g/VertexArray", Inherits::Object3D),
            ObjectType::VertexBuffer => ("javax/microedition/m3g/VertexBuffer", Inherits::Object3D),
            ObjectType::World => ("javax/microedition/m3g/World", Inherits::Node),
            ObjectType::Header | ObjectType::ExternalReference => return Err(Invalid),
            ObjectType::Unknown(tag) => {
                tracing::warn!("Skipping unsupported M3G object type {tag}");
                return Ok(Object::new(None));
            }
        };

        // Superclass fields precede the constructor arguments, so they are applied once the object exists.
        let object3d = Self::read_object3d(jvm, entries, input).await?;
        let transformable = match inherits {
            Inherits::Object3D => None,
            Inherits::Transformable | Inherits::Node => Some(Self::read_transformable(input)?),
        };
        let node = match inherits {
            Inherits::Object3D | Inherits::Transformable => None,
            Inherits::Node => Some(Self::read_node(jvm, entries, input)?),
        };

        let object = match tag {
            ObjectType::AnimationTrack => {
                let sequence = Self::reference(jvm, entries, input, "javax/microedition/m3g/KeyframeSequence")?;
                let controller = Self::reference(jvm, entries, input, "javax/microedition/m3g/AnimationController")?;
                let track = jvm
                    .new_class(class, "(Ljavax/microedition/m3g/KeyframeSequence;I)V", (sequence, input.uint()? as i32))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &track,
                        class,
                        "setController",
                        "(Ljavax/microedition/m3g/AnimationController;)V",
                        (controller,),
                    )
                    .await?;
                track
            }
            ObjectType::Image2D => Self::image(jvm, input).await?,
            ObjectType::TriangleStripArray => Self::strip(jvm, input).await?,
            ObjectType::Mesh | ObjectType::MorphingMesh | ObjectType::SkinnedMesh => Self::mesh(jvm, entries, input, tag).await?,
            ObjectType::Texture2D => {
                let image = Self::reference(jvm, entries, input, "javax/microedition/m3g/Image2D")?;
                jvm.new_class(class, "(Ljavax/microedition/m3g/Image2D;)V", (image,)).await?
            }
            ObjectType::Sprite3D => {
                let image = Self::reference(jvm, entries, input, "javax/microedition/m3g/Image2D")?;
                let appearance = Self::reference(jvm, entries, input, "javax/microedition/m3g/Appearance")?;
                let sprite = jvm
                    .new_class(
                        class,
                        "(ZLjavax/microedition/m3g/Image2D;Ljavax/microedition/m3g/Appearance;)V",
                        (input.boolean()?, image, appearance),
                    )
                    .await?;
                let crop = (input.uint()? as i32, input.uint()? as i32, input.uint()? as i32, input.uint()? as i32);
                let _: () = jvm.invoke_virtual(&sprite, class, "setCrop", "(IIII)V", crop).await?;
                sprite
            }
            ObjectType::KeyframeSequence => Self::sequence(jvm, input).await?,
            ObjectType::VertexArray => {
                let size = input.byte()?;
                let components = input.byte()?;
                let encoding = input.byte()?;
                let count = u16::from_le_bytes(input.take()?) as i32;
                let array = jvm.new_class(class, "(III)V", (count, components, size)).await?;
                let values = input.vertices(size, components, count, encoding)?;
                let storage: ClassInstanceRef<Array<i16>> = jvm.get_field(&array, class, "values", "[S").await?;
                jvm.store_array(&storage, 0, values).await?;
                array
            }
            _ => jvm.new_class(class, "()V", ()).await?,
        };

        Self::apply_object3d(jvm, &object, object3d).await?;
        if let Some(transformable) = transformable {
            Self::apply_transformable(jvm, &object, transformable).await?;
        }
        if let Some(node) = node {
            Self::apply_node(jvm, &object, node).await?;
        }
        Self::properties(jvm, entries, tag, class, &object, input).await?;
        Ok(object.into())
    }

    async fn read_object3d(jvm: &Jvm, entries: &mut [(Object, bool)], input: &mut Reader<'_>) -> Result<Object3DFields> {
        let user_id = input.uint()? as i32;
        let mut animation_tracks = Vec::new();
        for _ in 0..input.uint()? {
            animation_tracks.push(Self::reference(jvm, entries, input, "javax/microedition/m3g/AnimationTrack")?);
        }
        let parameter_count = input.uint()?;
        let user_parameters = if parameter_count == 0 {
            None
        } else {
            Some(Self::parameters(jvm, input, parameter_count).await?)
        };
        Ok(Object3DFields {
            user_id,
            animation_tracks,
            user_parameters,
        })
    }

    async fn apply_object3d(jvm: &Jvm, object: &Arc<dyn ClassInstance>, fields: Object3DFields) -> Result<()> {
        let _: () = jvm
            .invoke_virtual(object, "javax/microedition/m3g/Object3D", "setUserID", "(I)V", (fields.user_id,))
            .await?;
        for track in fields.animation_tracks {
            let _: () = jvm
                .invoke_virtual(
                    object,
                    "javax/microedition/m3g/Object3D",
                    "addAnimationTrack",
                    "(Ljavax/microedition/m3g/AnimationTrack;)V",
                    (track,),
                )
                .await?;
        }
        if let Some(parameters) = fields.user_parameters {
            let _: () = jvm
                .invoke_virtual(
                    object,
                    "javax/microedition/m3g/Object3D",
                    "setUserObject",
                    "(Ljava/lang/Object;)V",
                    (parameters,),
                )
                .await?;
        }
        Ok(())
    }

    fn read_transformable(input: &mut Reader<'_>) -> Result<TransformableFields> {
        let components = if input.boolean()? {
            Some(TransformComponents {
                translation: (input.float()?, input.float()?, input.float()?),
                scale: (input.float()?, input.float()?, input.float()?),
                orientation: (input.float()?, input.float()?, input.float()?, input.float()?),
            })
        } else {
            None
        };
        let transform = if input.boolean()? { Some(input.matrix()?) } else { None };
        Ok(TransformableFields { components, transform })
    }

    async fn apply_transformable(jvm: &Jvm, object: &Arc<dyn ClassInstance>, fields: TransformableFields) -> Result<()> {
        if let Some(components) = fields.components {
            let _: () = jvm
                .invoke_virtual(
                    object,
                    "javax/microedition/m3g/Transformable",
                    "setTranslation",
                    "(FFF)V",
                    components.translation,
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(object, "javax/microedition/m3g/Transformable", "setScale", "(FFF)V", components.scale)
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    object,
                    "javax/microedition/m3g/Transformable",
                    "setOrientation",
                    "(FFFF)V",
                    components.orientation,
                )
                .await?;
        }
        if let Some(matrix) = fields.transform {
            let transform = Self::transform(jvm, matrix).await?;
            let _: () = jvm
                .invoke_virtual(
                    object,
                    "javax/microedition/m3g/Transformable",
                    "setTransform",
                    "(Ljavax/microedition/m3g/Transform;)V",
                    (transform,),
                )
                .await?;
        }
        Ok(())
    }

    fn read_node(jvm: &Jvm, entries: &mut [(Object, bool)], input: &mut Reader<'_>) -> Result<NodeFields> {
        let rendering_enable = input.boolean()?;
        let picking_enable = input.boolean()?;
        let alpha_factor = input.byte()? as f32 / 255.0;
        let scope = input.uint()? as i32;
        let alignment = if input.boolean()? {
            let z_target = input.byte()?;
            let y_target = input.byte()?;
            let z_reference = Self::reference(jvm, entries, input, "javax/microedition/m3g/Node")?;
            let y_reference = Self::reference(jvm, entries, input, "javax/microedition/m3g/Node")?;
            Some(NodeAlignment {
                z_reference,
                z_target,
                y_reference,
                y_target,
            })
        } else {
            None
        };
        Ok(NodeFields {
            rendering_enable,
            picking_enable,
            alpha_factor,
            scope,
            alignment,
        })
    }

    async fn apply_node(jvm: &Jvm, object: &Arc<dyn ClassInstance>, fields: NodeFields) -> Result<()> {
        let _: () = jvm
            .invoke_virtual(
                object,
                "javax/microedition/m3g/Node",
                "setRenderingEnable",
                "(Z)V",
                (fields.rendering_enable,),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(
                object,
                "javax/microedition/m3g/Node",
                "setPickingEnable",
                "(Z)V",
                (fields.picking_enable,),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(object, "javax/microedition/m3g/Node", "setAlphaFactor", "(F)V", (fields.alpha_factor,))
            .await?;
        let _: () = jvm
            .invoke_virtual(object, "javax/microedition/m3g/Node", "setScope", "(I)V", (fields.scope,))
            .await?;
        if let Some(alignment) = fields.alignment {
            let _: () = jvm
                .invoke_virtual(
                    object,
                    "javax/microedition/m3g/Node",
                    "setAlignment",
                    "(Ljavax/microedition/m3g/Node;ILjavax/microedition/m3g/Node;I)V",
                    (alignment.z_reference, alignment.z_target, alignment.y_reference, alignment.y_target),
                )
                .await?;
        }
        Ok(())
    }

    async fn mesh(jvm: &Jvm, entries: &mut [(Object, bool)], input: &mut Reader<'_>, tag: ObjectType) -> Result<Arc<dyn ClassInstance>> {
        let vertices = Self::reference(jvm, entries, input, "javax/microedition/m3g/VertexBuffer")?;
        let mut indices = Vec::new();
        let mut appearances = Vec::new();
        for _ in 0..input.uint()? {
            indices.push(Self::reference(jvm, entries, input, "javax/microedition/m3g/IndexBuffer")?);
            appearances.push(Self::reference(jvm, entries, input, "javax/microedition/m3g/Appearance")?);
        }
        let buffers = jvm.instantiate_array("Ljavax/microedition/m3g/IndexBuffer;", indices.len()).await?;
        jvm.store_array(&buffers, 0, indices).await?;
        let materials = jvm.instantiate_array("Ljavax/microedition/m3g/Appearance;", appearances.len()).await?;
        jvm.store_array(&materials, 0, appearances).await?;
        if tag == ObjectType::MorphingMesh {
            let mut targets = Vec::new();
            let mut weights = Vec::new();
            for _ in 0..input.uint()? {
                targets.push(Self::reference(jvm, entries, input, "javax/microedition/m3g/VertexBuffer")?);
                weights.push(input.float()?);
            }
            let array = jvm.instantiate_array("Ljavax/microedition/m3g/VertexBuffer;", targets.len()).await?;
            jvm.store_array(&array, 0, targets).await?;
            let mesh = jvm
                .new_class(
                    "javax/microedition/m3g/MorphingMesh",
                    "(Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/IndexBuffer;[Ljavax/microedition/m3g/Appearance;)V",
                    (vertices, array, buffers, materials),
                )
                .await?;
            let values = jvm.instantiate_array("F", weights.len()).await?;
            jvm.store_array(&values, 0, weights).await?;
            let _: () = jvm
                .invoke_virtual(&mesh, "javax/microedition/m3g/MorphingMesh", "setWeights", "([F)V", (values,))
                .await?;
            return Ok(mesh);
        }
        if tag == ObjectType::SkinnedMesh {
            let skeleton = Self::reference(jvm, entries, input, "javax/microedition/m3g/Group")?;
            let mesh = jvm
                .new_class(
                    "javax/microedition/m3g/SkinnedMesh",
                    "(Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/IndexBuffer;[Ljavax/microedition/m3g/Appearance;Ljavax/microedition/m3g/Group;)V",
                    (vertices, buffers, materials, skeleton),
                )
                .await?;
            for _ in 0..input.uint()? {
                let bone = Self::reference(jvm, entries, input, "javax/microedition/m3g/Node")?;
                let first = input.uint()? as i32;
                let count = input.uint()? as i32;
                let weight = input.uint()? as i32;
                let _: () = jvm
                    .invoke_virtual(
                        &mesh,
                        "javax/microedition/m3g/SkinnedMesh",
                        "addTransform",
                        "(Ljavax/microedition/m3g/Node;III)V",
                        (bone, weight, first, count),
                    )
                    .await?;
            }
            return Ok(mesh);
        }
        Ok(jvm
            .new_class(
                "javax/microedition/m3g/Mesh",
                "(Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/IndexBuffer;[Ljavax/microedition/m3g/Appearance;)V",
                (vertices, buffers, materials),
            )
            .await?)
    }

    async fn properties(
        jvm: &Jvm,
        entries: &mut [(Object, bool)],
        tag: ObjectType,
        class: &str,
        object: &Arc<dyn ClassInstance>,
        input: &mut Reader<'_>,
    ) -> Result<()> {
        match tag {
            ObjectType::AnimationController => {
                let speed = input.float()?;
                let weight = input.float()?;
                let interval = (input.uint()? as i32, input.uint()? as i32);
                let position = input.float()?;
                let time = input.uint()? as i32;
                let _: () = jvm.invoke_virtual(object, class, "setSpeed", "(FI)V", (speed, time)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setWeight", "(F)V", (weight,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setActiveInterval", "(II)V", interval).await?;
                let _: () = jvm.invoke_virtual(object, class, "setPosition", "(FI)V", (position, time)).await?;
            }
            ObjectType::Appearance => {
                let _: () = jvm
                    .invoke_virtual(object, class, "setLayer", "(I)V", (input.byte()? as i8 as i32,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setCompositingMode",
                        "(Ljavax/microedition/m3g/CompositingMode;)V",
                        (Self::reference(jvm, entries, input, "javax/microedition/m3g/CompositingMode")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setFog",
                        "(Ljavax/microedition/m3g/Fog;)V",
                        (Self::reference(jvm, entries, input, "javax/microedition/m3g/Fog")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setPolygonMode",
                        "(Ljavax/microedition/m3g/PolygonMode;)V",
                        (Self::reference(jvm, entries, input, "javax/microedition/m3g/PolygonMode")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setMaterial",
                        "(Ljavax/microedition/m3g/Material;)V",
                        (Self::reference(jvm, entries, input, "javax/microedition/m3g/Material")?,),
                    )
                    .await?;
                for unit in 0..input.uint()? {
                    let texture = Self::reference(jvm, entries, input, "javax/microedition/m3g/Texture2D")?;
                    let _: () = jvm
                        .invoke_virtual(
                            object,
                            class,
                            "setTexture",
                            "(ILjavax/microedition/m3g/Texture2D;)V",
                            (unit as i32, texture),
                        )
                        .await?;
                }
            }
            ObjectType::Background => {
                let _: () = jvm.invoke_virtual(object, class, "setColor", "(I)V", (input.rgba()?,)).await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setImage",
                        "(Ljavax/microedition/m3g/Image2D;)V",
                        (Self::reference(jvm, entries, input, "javax/microedition/m3g/Image2D")?,),
                    )
                    .await?;
                let (mode_x, mode_y) = (input.byte()?, input.byte()?);
                let _: () = jvm.invoke_virtual(object, class, "setImageMode", "(II)V", (mode_x, mode_y)).await?;
                let (crop_x, crop_y, crop_width, crop_height) =
                    (input.uint()? as i32, input.uint()? as i32, input.uint()? as i32, input.uint()? as i32);
                let _: () = jvm
                    .invoke_virtual(object, class, "setCrop", "(IIII)V", (crop_x, crop_y, crop_width, crop_height))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setDepthClearEnable", "(Z)V", (input.boolean()?,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setColorClearEnable", "(Z)V", (input.boolean()?,))
                    .await?;
            }
            ObjectType::Camera => match input.byte()? {
                Camera::GENERIC => {
                    let transform = Self::transform(jvm, input.matrix()?).await?;
                    let _: () = jvm
                        .invoke_virtual(object, class, "setGeneric", "(Ljavax/microedition/m3g/Transform;)V", (transform,))
                        .await?;
                }
                Camera::PARALLEL => {
                    let (height, aspect_ratio, near, far) = (input.float()?, input.float()?, input.float()?, input.float()?);
                    let _: () = jvm
                        .invoke_virtual(object, class, "setParallel", "(FFFF)V", (height, aspect_ratio, near, far))
                        .await?;
                }
                Camera::PERSPECTIVE => {
                    let (field_of_view, aspect_ratio, near, far) = (input.float()?, input.float()?, input.float()?, input.float()?);
                    let _: () = jvm
                        .invoke_virtual(object, class, "setPerspective", "(FFFF)V", (field_of_view, aspect_ratio, near, far))
                        .await?;
                }
                _ => return Err(Invalid),
            },
            ObjectType::CompositingMode => {
                let _: () = jvm
                    .invoke_virtual(object, class, "setDepthTestEnable", "(Z)V", (input.boolean()?,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setDepthWriteEnable", "(Z)V", (input.boolean()?,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setColorWriteEnable", "(Z)V", (input.boolean()?,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setAlphaWriteEnable", "(Z)V", (input.boolean()?,))
                    .await?;
                let _: () = jvm.invoke_virtual(object, class, "setBlending", "(I)V", (input.byte()?,)).await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setAlphaThreshold", "(F)V", (input.byte()? as f32 / 255.0,))
                    .await?;
                let (factor, units) = (input.float()?, input.float()?);
                let _: () = jvm.invoke_virtual(object, class, "setDepthOffset", "(FF)V", (factor, units)).await?;
            }
            ObjectType::Fog => {
                let _: () = jvm.invoke_virtual(object, class, "setColor", "(I)V", (input.rgb()?,)).await?;
                let mode = input.byte()?;
                let _: () = jvm.invoke_virtual(object, class, "setMode", "(I)V", (mode,)).await?;
                if mode == Fog::EXPONENTIAL {
                    let _: () = jvm.invoke_virtual(object, class, "setDensity", "(F)V", (input.float()?,)).await?;
                } else {
                    let (near, far) = (input.float()?, input.float()?);
                    let _: () = jvm.invoke_virtual(object, class, "setLinear", "(FF)V", (near, far)).await?;
                }
            }
            ObjectType::PolygonMode => {
                let _: () = jvm.invoke_virtual(object, class, "setCulling", "(I)V", (input.byte()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setShading", "(I)V", (input.byte()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setWinding", "(I)V", (input.byte()?,)).await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setTwoSidedLightingEnable", "(Z)V", (input.boolean()?,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setLocalCameraLightingEnable", "(Z)V", (input.boolean()?,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setPerspectiveCorrectionEnable", "(Z)V", (input.boolean()?,))
                    .await?;
            }
            ObjectType::Group | ObjectType::World => {
                for _ in 0..input.uint()? {
                    let child = Self::reference(jvm, entries, input, "javax/microedition/m3g/Node")?;
                    if !child.is_null() {
                        let _: () = jvm
                            .invoke_virtual(
                                object,
                                "javax/microedition/m3g/Group",
                                "addChild",
                                "(Ljavax/microedition/m3g/Node;)V",
                                (child,),
                            )
                            .await?;
                    }
                }
                if tag == ObjectType::World {
                    let camera = Self::reference(jvm, entries, input, "javax/microedition/m3g/Camera")?;
                    if !camera.is_null() {
                        let _: () = jvm
                            .invoke_virtual(object, class, "setActiveCamera", "(Ljavax/microedition/m3g/Camera;)V", (camera,))
                            .await?;
                    }
                    let _: () = jvm
                        .invoke_virtual(
                            object,
                            class,
                            "setBackground",
                            "(Ljavax/microedition/m3g/Background;)V",
                            (Self::reference(jvm, entries, input, "javax/microedition/m3g/Background")?,),
                        )
                        .await?;
                }
            }
            ObjectType::Light => {
                let (constant, linear, quadratic) = (input.float()?, input.float()?, input.float()?);
                let _: () = jvm
                    .invoke_virtual(object, class, "setAttenuation", "(FFF)V", (constant, linear, quadratic))
                    .await?;
                let _: () = jvm.invoke_virtual(object, class, "setColor", "(I)V", (input.rgb()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setMode", "(I)V", (input.byte()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setIntensity", "(F)V", (input.float()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setSpotAngle", "(F)V", (input.float()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setSpotExponent", "(F)V", (input.float()?,)).await?;
            }
            ObjectType::Material => {
                let _: () = jvm
                    .invoke_virtual(object, class, "setColor", "(II)V", (Material::AMBIENT, input.rgb()?))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setColor", "(II)V", (Material::DIFFUSE, input.rgba()?))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setColor", "(II)V", (Material::EMISSIVE, input.rgb()?))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setColor", "(II)V", (Material::SPECULAR, input.rgb()?))
                    .await?;
                let _: () = jvm.invoke_virtual(object, class, "setShininess", "(F)V", (input.float()?,)).await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setVertexColorTrackingEnable", "(Z)V", (input.boolean()?,))
                    .await?;
            }
            ObjectType::Texture2D => {
                let _: () = jvm.invoke_virtual(object, class, "setBlendColor", "(I)V", (input.rgb()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setBlending", "(I)V", (input.byte()?,)).await?;
                let (wrap_s, wrap_t) = (input.byte()?, input.byte()?);
                let _: () = jvm.invoke_virtual(object, class, "setWrapping", "(II)V", (wrap_s, wrap_t)).await?;
                let (level_filter, image_filter) = (input.byte()?, input.byte()?);
                let _: () = jvm
                    .invoke_virtual(object, class, "setFiltering", "(II)V", (level_filter, image_filter))
                    .await?;
            }
            ObjectType::VertexBuffer => {
                let _: () = jvm.invoke_virtual(object, class, "setDefaultColor", "(I)V", (input.rgba()?,)).await?;
                let positions = Self::reference(jvm, entries, input, "javax/microedition/m3g/VertexArray")?;
                let bias = jvm.instantiate_array("F", 3).await?;
                jvm.store_array(&bias, 0, [input.float()?, input.float()?, input.float()?]).await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setPositions",
                        "(Ljavax/microedition/m3g/VertexArray;F[F)V",
                        (positions, input.float()?, bias.clone()),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setNormals",
                        "(Ljavax/microedition/m3g/VertexArray;)V",
                        (Self::reference(jvm, entries, input, "javax/microedition/m3g/VertexArray")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setColors",
                        "(Ljavax/microedition/m3g/VertexArray;)V",
                        (Self::reference(jvm, entries, input, "javax/microedition/m3g/VertexArray")?,),
                    )
                    .await?;
                for unit in 0..input.uint()? {
                    let coordinates = Self::reference(jvm, entries, input, "javax/microedition/m3g/VertexArray")?;
                    let values = [input.float()?, input.float()?, input.float()?];
                    // Some exporters fill all three bias slots even for two-component coordinates.
                    // setTexCoords consumes just the components present in the array.
                    jvm.store_array(&bias, 0, values).await?;
                    let _: () = jvm
                        .invoke_virtual(
                            object,
                            class,
                            "setTexCoords",
                            "(ILjavax/microedition/m3g/VertexArray;F[F)V",
                            (unit as i32, coordinates, input.float()?, bias.clone()),
                        )
                        .await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
