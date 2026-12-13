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

    async fn strip(jvm: &Jvm, r: &mut Reader<'_>) -> Result<Arc<dyn ClassInstance>> {
        let encoding = IndexEncoding::try_from(r.byte()?)?;
        let mut indices = Vec::new();
        let explicit = matches!(encoding, IndexEncoding::Explicit32 | IndexEncoding::Explicit8 | IndexEncoding::Explicit16);
        let count = if explicit { r.uint()? } else { 1 };
        for _ in 0..count {
            indices.push(match encoding {
                IndexEncoding::Start32 | IndexEncoding::Explicit32 => r.uint()? as i32,
                IndexEncoding::Start8 | IndexEncoding::Explicit8 => r.byte()?,
                IndexEncoding::Start16 | IndexEncoding::Explicit16 => u16::from_le_bytes(r.take()?) as i32,
            });
        }
        let mut lengths = Vec::new();
        for _ in 0..r.uint()? {
            lengths.push(r.uint()? as i32);
        }
        if !explicit {
            let first = indices[0] as i64;
            let end = first + lengths.iter().map(|&v| v as i64).sum::<i64>();
            if first < 0 || end > 65536 || lengths.iter().any(|&v| v < 3) {
                return Err(Invalid);
            }
            indices = (first as i32..end as i32).collect();
        }
        let values = jvm.instantiate_array("I", indices.len()).await?;
        jvm.store_array(&values, 0, indices).await?;
        let strips = jvm.instantiate_array("I", lengths.len()).await?;
        jvm.store_array(&strips, 0, lengths).await?;
        Ok(jvm
            .new_class("javax/microedition/m3g/TriangleStripArray", "([I[I)V", (values, strips))
            .await?)
    }

    async fn image(jvm: &Jvm, r: &mut Reader<'_>) -> Result<Arc<dyn ClassInstance>> {
        let format = r.byte()?;
        let mutable = r.boolean()?;
        let width = r.uint()? as i32;
        let height = r.uint()? as i32;
        if mutable {
            return Ok(jvm.new_class("javax/microedition/m3g/Image2D", "(III)V", (format, width, height)).await?);
        }
        let palette = r.bytes()?;
        let pixels = r.bytes()?;
        let stride = match format {
            Image2D::ALPHA | Image2D::LUMINANCE => 1,
            Image2D::LUMINANCE_ALPHA => 2,
            Image2D::RGB => 3,
            Image2D::RGBA => 4,
            _ => return Err(Invalid),
        };
        let palette = &palette[..palette.len().min(256 * stride)];
        if width <= 0 || height <= 0 || !palette.len().is_multiple_of(stride) {
            return Err(Invalid);
        }
        let step = if palette.is_empty() { stride } else { 1 };
        let len = width.checked_mul(height).and_then(|n| n.checked_mul(step as i32)).ok_or(Invalid)?;
        let pixels = pixels.get(..len as usize).ok_or(Invalid)?;
        // Some indexed images use a zero-filled fourth byte for the entire opaque palette.
        let opaque = format == Image2D::RGBA && !palette.is_empty() && palette.chunks_exact(stride).all(|entry| entry[3] == 0);
        let mut colors = Vec::new();
        for pixel in pixels.chunks_exact(step) {
            let pixel = if palette.is_empty() {
                pixel
            } else {
                let offset = pixel[0] as usize * stride;
                palette.get(offset..offset + stride).ok_or(Invalid)?
            };
            let argb = match format {
                Image2D::ALPHA => [pixel[0], 255, 255, 255],
                Image2D::LUMINANCE => [255, pixel[0], pixel[0], pixel[0]],
                Image2D::LUMINANCE_ALPHA => [pixel[1], pixel[0], pixel[0], pixel[0]],
                Image2D::RGB => [255, pixel[0], pixel[1], pixel[2]],
                _ => [if opaque { 255 } else { pixel[3] }, pixel[0], pixel[1], pixel[2]],
            };
            colors.push(i32::from_be_bytes(argb));
        }
        Ok(Image2D::from_pixels(jvm, format, width, height, colors).await?)
    }

    fn reference(jvm: &Jvm, entries: &mut [(Object, bool)], input: &mut Reader<'_>, class: &str) -> Result<Object> {
        let index = input.uint()?;
        let (object, used) = entries.get_mut(index).ok_or(Invalid)?;
        if index == 1 || object.instance.as_deref().is_some_and(|value| !jvm.is_instance(value, class)) {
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

    async fn parameters(jvm: &Jvm, r: &mut Reader<'_>, count: usize) -> Result<Arc<dyn ClassInstance>> {
        let table = jvm.new_class("java/util/Hashtable", "()V", ()).await?;
        for _ in 0..count {
            let key = jvm.new_class("java/lang/Integer", "(I)V", (r.uint()? as i32,)).await?;
            let data = r.bytes()?;
            let value = jvm.instantiate_array("B", data.len()).await?;
            jvm.store_array(&value, 0, data.iter().map(|&b| b as i8)).await?;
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
        let r = &mut Reader(records.bytes()?);
        let class = match tag {
            ObjectType::Appearance => "javax/microedition/m3g/Appearance",
            ObjectType::Background => "javax/microedition/m3g/Background",
            ObjectType::Camera => "javax/microedition/m3g/Camera",
            ObjectType::CompositingMode => "javax/microedition/m3g/CompositingMode",
            ObjectType::Fog => "javax/microedition/m3g/Fog",
            ObjectType::PolygonMode => "javax/microedition/m3g/PolygonMode",
            ObjectType::Group => "javax/microedition/m3g/Group",
            ObjectType::Image2D => "javax/microedition/m3g/Image2D",
            ObjectType::TriangleStripArray => "javax/microedition/m3g/TriangleStripArray",
            ObjectType::Light => "javax/microedition/m3g/Light",
            ObjectType::Material => "javax/microedition/m3g/Material",
            ObjectType::Mesh => "javax/microedition/m3g/Mesh",
            ObjectType::Texture2D => "javax/microedition/m3g/Texture2D",
            ObjectType::VertexArray => "javax/microedition/m3g/VertexArray",
            ObjectType::VertexBuffer => "javax/microedition/m3g/VertexBuffer",
            ObjectType::World => "javax/microedition/m3g/World",
            ObjectType::Header | ObjectType::ExternalReference => return Err(Invalid),
            ObjectType::Unknown(tag) => {
                tracing::warn!("Skipping unsupported M3G object type {tag}");
                return Ok(Object::new(None));
            }
        };
        let id = r.uint()? as i32;
        for _ in 0..r.uint()? {
            Self::reference(jvm, entries, r, "javax/microedition/m3g/AnimationTrack")?;
        }
        let count = r.uint()?;
        let parameters = if count != 0 {
            Some(Self::parameters(jvm, r, count).await?)
        } else {
            None
        };

        // The superclass records precede the arguments needed by the concrete constructor.
        let node = matches!(
            tag,
            ObjectType::Camera | ObjectType::Group | ObjectType::Light | ObjectType::Mesh | ObjectType::World
        );
        let transformable = node || tag == ObjectType::Texture2D;
        let components = if transformable && r.boolean()? {
            let translation = (r.float()?, r.float()?, r.float()?);
            let scale = (r.float()?, r.float()?, r.float()?);
            let orientation = (r.float()?, r.float()?, r.float()?, r.float()?);
            Some((translation, scale, orientation))
        } else {
            None
        };
        let matrix = if transformable && r.boolean()? { Some(r.matrix()?) } else { None };
        let flags = if node {
            Some((r.boolean()?, r.boolean()?, r.byte()? as f32 / 255.0, r.uint()? as i32))
        } else {
            None
        };
        let alignment = if node && r.boolean()? {
            let z = r.byte()?;
            let y = r.byte()?;
            Some((
                Self::reference(jvm, entries, r, "javax/microedition/m3g/Node")?,
                z,
                Self::reference(jvm, entries, r, "javax/microedition/m3g/Node")?,
                y,
            ))
        } else {
            None
        };
        let object = match tag {
            ObjectType::Image2D => Self::image(jvm, r).await?,
            ObjectType::TriangleStripArray => Self::strip(jvm, r).await?,
            ObjectType::Mesh => Self::mesh(jvm, entries, r).await?,
            ObjectType::Texture2D => {
                let image = Self::reference(jvm, entries, r, "javax/microedition/m3g/Image2D")?;
                jvm.new_class(class, "(Ljavax/microedition/m3g/Image2D;)V", (image,)).await?
            }
            ObjectType::VertexArray => {
                let size = r.byte()?;
                let components = r.byte()?;
                let encoding = r.byte()?;
                let count = u16::from_le_bytes(r.take()?) as i32;
                let array = jvm.new_class(class, "(III)V", (count, components, size)).await?;
                let values = r.vertices(size, components, count, encoding)?;
                let storage: ClassInstanceRef<Array<i16>> = jvm.get_field(&array, class, "values", "[S").await?;
                jvm.store_array(&storage, 0, values).await?;
                array
            }
            _ => jvm.new_class(class, "()V", ()).await?,
        };
        let _: () = jvm
            .invoke_virtual(&object, "javax/microedition/m3g/Object3D", "setUserID", "(I)V", (id,))
            .await?;
        if let Some(parameters) = parameters {
            let _: () = jvm
                .invoke_virtual(
                    &object,
                    "javax/microedition/m3g/Object3D",
                    "setUserObject",
                    "(Ljava/lang/Object;)V",
                    (parameters,),
                )
                .await?;
        }
        if let Some((translation, scale, orientation)) = components {
            let _: () = jvm
                .invoke_virtual(&object, "javax/microedition/m3g/Transformable", "setTranslation", "(FFF)V", translation)
                .await?;
            let _: () = jvm
                .invoke_virtual(&object, "javax/microedition/m3g/Transformable", "setScale", "(FFF)V", scale)
                .await?;
            let _: () = jvm
                .invoke_virtual(&object, "javax/microedition/m3g/Transformable", "setOrientation", "(FFFF)V", orientation)
                .await?;
        }
        if let Some(matrix) = matrix {
            let transform = Self::transform(jvm, matrix).await?;
            let _: () = jvm
                .invoke_virtual(
                    &object,
                    "javax/microedition/m3g/Transformable",
                    "setTransform",
                    "(Ljavax/microedition/m3g/Transform;)V",
                    (transform,),
                )
                .await?;
        }
        if let Some((rendering, picking, alpha, scope)) = flags {
            let _: () = jvm
                .invoke_virtual(&object, "javax/microedition/m3g/Node", "setRenderingEnable", "(Z)V", (rendering,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&object, "javax/microedition/m3g/Node", "setPickingEnable", "(Z)V", (picking,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&object, "javax/microedition/m3g/Node", "setAlphaFactor", "(F)V", (alpha,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&object, "javax/microedition/m3g/Node", "setScope", "(I)V", (scope,))
                .await?;
        }
        if let Some(alignment) = alignment {
            let _: () = jvm
                .invoke_virtual(
                    &object,
                    "javax/microedition/m3g/Node",
                    "setAlignment",
                    "(Ljavax/microedition/m3g/Node;ILjavax/microedition/m3g/Node;I)V",
                    alignment,
                )
                .await?;
        }
        Self::properties(jvm, entries, tag, class, &object, r).await?;
        Ok(object.into())
    }

    async fn mesh(jvm: &Jvm, entries: &mut [(Object, bool)], r: &mut Reader<'_>) -> Result<Arc<dyn ClassInstance>> {
        let vertices = Self::reference(jvm, entries, r, "javax/microedition/m3g/VertexBuffer")?;
        let mut indices = Vec::new();
        let mut appearances = Vec::new();
        for _ in 0..r.uint()? {
            indices.push(Self::reference(jvm, entries, r, "javax/microedition/m3g/IndexBuffer")?);
            appearances.push(Self::reference(jvm, entries, r, "javax/microedition/m3g/Appearance")?);
        }
        let buffers = jvm.instantiate_array("Ljavax/microedition/m3g/IndexBuffer;", indices.len()).await?;
        jvm.store_array(&buffers, 0, indices).await?;
        let materials = jvm.instantiate_array("Ljavax/microedition/m3g/Appearance;", appearances.len()).await?;
        jvm.store_array(&materials, 0, appearances).await?;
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
        r: &mut Reader<'_>,
    ) -> Result<()> {
        match tag {
            ObjectType::Appearance => {
                let _: () = jvm.invoke_virtual(object, class, "setLayer", "(I)V", (r.byte()? as i8 as i32,)).await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setCompositingMode",
                        "(Ljavax/microedition/m3g/CompositingMode;)V",
                        (Self::reference(jvm, entries, r, "javax/microedition/m3g/CompositingMode")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setFog",
                        "(Ljavax/microedition/m3g/Fog;)V",
                        (Self::reference(jvm, entries, r, "javax/microedition/m3g/Fog")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setPolygonMode",
                        "(Ljavax/microedition/m3g/PolygonMode;)V",
                        (Self::reference(jvm, entries, r, "javax/microedition/m3g/PolygonMode")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setMaterial",
                        "(Ljavax/microedition/m3g/Material;)V",
                        (Self::reference(jvm, entries, r, "javax/microedition/m3g/Material")?,),
                    )
                    .await?;
                for unit in 0..r.uint()? {
                    let texture = Self::reference(jvm, entries, r, "javax/microedition/m3g/Texture2D")?;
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
                let _: () = jvm.invoke_virtual(object, class, "setColor", "(I)V", (r.rgba()?,)).await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setImage",
                        "(Ljavax/microedition/m3g/Image2D;)V",
                        (Self::reference(jvm, entries, r, "javax/microedition/m3g/Image2D")?,),
                    )
                    .await?;
                let _: () = jvm.invoke_virtual(object, class, "setImageMode", "(II)V", (r.byte()?, r.byte()?)).await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setCrop",
                        "(IIII)V",
                        (r.uint()? as i32, r.uint()? as i32, r.uint()? as i32, r.uint()? as i32),
                    )
                    .await?;
                let _: () = jvm.invoke_virtual(object, class, "setDepthClearEnable", "(Z)V", (r.boolean()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setColorClearEnable", "(Z)V", (r.boolean()?,)).await?;
            }
            ObjectType::Camera => match r.byte()? {
                Camera::GENERIC => {
                    let transform = Self::transform(jvm, r.matrix()?).await?;
                    let _: () = jvm
                        .invoke_virtual(object, class, "setGeneric", "(Ljavax/microedition/m3g/Transform;)V", (transform,))
                        .await?;
                }
                kind @ (Camera::PARALLEL | Camera::PERSPECTIVE) => {
                    let method = if kind == Camera::PARALLEL { "setParallel" } else { "setPerspective" };
                    let _: () = jvm
                        .invoke_virtual(object, class, method, "(FFFF)V", (r.float()?, r.float()?, r.float()?, r.float()?))
                        .await?;
                }
                _ => return Err(Invalid),
            },
            ObjectType::CompositingMode => {
                let _: () = jvm.invoke_virtual(object, class, "setDepthTestEnable", "(Z)V", (r.boolean()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setDepthWriteEnable", "(Z)V", (r.boolean()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setColorWriteEnable", "(Z)V", (r.boolean()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setAlphaWriteEnable", "(Z)V", (r.boolean()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setBlending", "(I)V", (r.byte()?,)).await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setAlphaThreshold", "(F)V", (r.byte()? as f32 / 255.0,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setDepthOffset", "(FF)V", (r.float()?, r.float()?))
                    .await?;
            }
            ObjectType::Fog => {
                let _: () = jvm.invoke_virtual(object, class, "setColor", "(I)V", (r.rgb()?,)).await?;
                let mode = r.byte()?;
                let _: () = jvm.invoke_virtual(object, class, "setMode", "(I)V", (mode,)).await?;
                if mode == Fog::EXPONENTIAL {
                    let _: () = jvm.invoke_virtual(object, class, "setDensity", "(F)V", (r.float()?,)).await?;
                } else {
                    let _: () = jvm.invoke_virtual(object, class, "setLinear", "(FF)V", (r.float()?, r.float()?)).await?;
                }
            }
            ObjectType::PolygonMode => {
                let _: () = jvm.invoke_virtual(object, class, "setCulling", "(I)V", (r.byte()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setShading", "(I)V", (r.byte()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setWinding", "(I)V", (r.byte()?,)).await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setTwoSidedLightingEnable", "(Z)V", (r.boolean()?,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setLocalCameraLightingEnable", "(Z)V", (r.boolean()?,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setPerspectiveCorrectionEnable", "(Z)V", (r.boolean()?,))
                    .await?;
            }
            ObjectType::Group | ObjectType::World => {
                for _ in 0..r.uint()? {
                    let child = Self::reference(jvm, entries, r, "javax/microedition/m3g/Node")?;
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
                    let camera = Self::reference(jvm, entries, r, "javax/microedition/m3g/Camera")?;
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
                            (Self::reference(jvm, entries, r, "javax/microedition/m3g/Background")?,),
                        )
                        .await?;
                }
            }
            ObjectType::Light => {
                let _: () = jvm
                    .invoke_virtual(object, class, "setAttenuation", "(FFF)V", (r.float()?, r.float()?, r.float()?))
                    .await?;
                let _: () = jvm.invoke_virtual(object, class, "setColor", "(I)V", (r.rgb()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setMode", "(I)V", (r.byte()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setIntensity", "(F)V", (r.float()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setSpotAngle", "(F)V", (r.float()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setSpotExponent", "(F)V", (r.float()?,)).await?;
            }
            ObjectType::Material => {
                let _: () = jvm
                    .invoke_virtual(object, class, "setColor", "(II)V", (Material::AMBIENT, r.rgb()?))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setColor", "(II)V", (Material::DIFFUSE, r.rgba()?))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setColor", "(II)V", (Material::EMISSIVE, r.rgb()?))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setColor", "(II)V", (Material::SPECULAR, r.rgb()?))
                    .await?;
                let _: () = jvm.invoke_virtual(object, class, "setShininess", "(F)V", (r.float()?,)).await?;
                let _: () = jvm
                    .invoke_virtual(object, class, "setVertexColorTrackingEnable", "(Z)V", (r.boolean()?,))
                    .await?;
            }
            ObjectType::Texture2D => {
                let _: () = jvm.invoke_virtual(object, class, "setBlendColor", "(I)V", (r.rgb()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setBlending", "(I)V", (r.byte()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setWrapping", "(II)V", (r.byte()?, r.byte()?)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setFiltering", "(II)V", (r.byte()?, r.byte()?)).await?;
            }
            ObjectType::VertexBuffer => {
                let _: () = jvm.invoke_virtual(object, class, "setDefaultColor", "(I)V", (r.rgba()?,)).await?;
                let positions = Self::reference(jvm, entries, r, "javax/microedition/m3g/VertexArray")?;
                let bias = jvm.instantiate_array("F", 3).await?;
                jvm.store_array(&bias, 0, [r.float()?, r.float()?, r.float()?]).await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setPositions",
                        "(Ljavax/microedition/m3g/VertexArray;F[F)V",
                        (positions, r.float()?, bias.clone()),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setNormals",
                        "(Ljavax/microedition/m3g/VertexArray;)V",
                        (Self::reference(jvm, entries, r, "javax/microedition/m3g/VertexArray")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setColors",
                        "(Ljavax/microedition/m3g/VertexArray;)V",
                        (Self::reference(jvm, entries, r, "javax/microedition/m3g/VertexArray")?,),
                    )
                    .await?;
                for unit in 0..r.uint()? {
                    let coords = Self::reference(jvm, entries, r, "javax/microedition/m3g/VertexArray")?;
                    let values = [r.float()?, r.float()?, r.float()?];
                    // Some exporters fill all three bias slots even for two-component coordinates.
                    // setTexCoords consumes just the components present in the array.
                    jvm.store_array(&bias, 0, values).await?;
                    let _: () = jvm
                        .invoke_virtual(
                            object,
                            class,
                            "setTexCoords",
                            "(ILjavax/microedition/m3g/VertexArray;F[F)V",
                            (unit as i32, coords, r.float()?, bias.clone()),
                        )
                        .await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
