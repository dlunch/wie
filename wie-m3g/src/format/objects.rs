use alloc::{sync::Arc, vec::Vec};

use jvm::{Array, ClassInstance, ClassInstanceRef, Jvm};
use rustjava_runtime::classes::java::lang::Object as JavaObject;

use crate::classes::javax::microedition::m3g::{Camera, Fog, Image2D, Material};

use super::{Error::Invalid, Object, Objects, Reader, Result};

impl Reader<'_> {
    fn matrix(&mut self) -> Result<[f32; 16]> {
        let mut values = [0.0; 16];
        for value in &mut values {
            *value = self.float()?;
        }
        Ok(values)
    }

    fn vertices(&mut self, size: i32, components: i32, count: i32, encoding: i32) -> Result<Vec<i16>> {
        if !matches!(encoding, 0 | 1) {
            return Err(Invalid);
        }
        let mut values = Vec::new();
        for _ in 0..count {
            for _ in 0..components {
                let mut value = if size == 1 {
                    self.byte()? as i8 as i16
                } else {
                    i16::from_le_bytes(self.take()?)
                };
                if encoding == 1 && values.len() >= components as usize {
                    value = value.wrapping_add(values[values.len() - components as usize]);
                }
                values.push(if size == 1 { value as i8 as i16 } else { value });
            }
        }
        Ok(values)
    }

    async fn sequence(&mut self, jvm: &Jvm) -> Result<Arc<dyn ClassInstance>> {
        let interpolation = self.byte()?;
        let repeat = self.byte()?;
        let encoding = self.byte()?;
        let duration = self.uint()? as i32;
        let range = (self.uint()? as i32, self.uint()? as i32);
        let size = self.uint()?;
        let count = self.uint()?;
        let width = match encoding {
            0 => 4,
            1 => 1,
            2 => 2,
            _ => return Err(Invalid),
        };
        // Check the record bounds before allocating the Java keyframe arrays.
        if count == 0 || size > self.0.len() / count / width {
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
        if encoding != 0 {
            for _ in 0..size {
                bias.push(self.float()?);
            }
            for _ in 0..size {
                scale.push(self.float()?);
            }
        }
        let vector = jvm.instantiate_array("F", size).await?;
        for i in 0..count {
            let time = self.uint()? as i32;
            let mut values = Vec::with_capacity(size);
            for k in 0..size {
                values.push(match encoding {
                    0 => self.float()?,
                    1 => bias[k] + scale[k] * (self.byte()? as f32 / 255.0),
                    _ => bias[k] + scale[k] * (u16::from_le_bytes(self.take()?) as f32 / 65535.0),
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

    async fn strip(&mut self, jvm: &Jvm) -> Result<Arc<dyn ClassInstance>> {
        let encoding = self.byte()?;
        let mut indices = Vec::new();
        let explicit = encoding >= 128;
        let count = if explicit { self.uint()? } else { 1 };
        for _ in 0..count {
            indices.push(match encoding {
                0 | 128 => self.uint()? as i32,
                1 | 129 => self.byte()?,
                2 | 130 => u16::from_le_bytes(self.take()?) as i32,
                _ => return Err(Invalid),
            });
        }
        let mut lengths = Vec::new();
        for _ in 0..self.uint()? {
            lengths.push(self.uint()? as i32);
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

    async fn image(&mut self, jvm: &Jvm) -> Result<Arc<dyn ClassInstance>> {
        let format = self.byte()?;
        let mutable = self.boolean()?;
        let width = self.uint()? as i32;
        let height = self.uint()? as i32;
        if mutable {
            return Ok(jvm.new_class("javax/microedition/m3g/Image2D", "(III)V", (format, width, height)).await?);
        }
        let palette = self.bytes()?;
        let pixels = self.bytes()?;
        let mut colors = Image2D::decode(format, width, height, pixels, (!palette.is_empty()).then_some(palette)).ok_or(Invalid)?;
        // Some files use a zero-filled fourth byte for the entire opaque palette.
        if format == Image2D::RGBA && !palette.is_empty() && palette.as_chunks::<4>().0.iter().all(|entry| entry[3] == 0) {
            for color in &mut colors {
                *color |= 0xff000000u32 as i32;
            }
        }
        Ok(Image2D::from_pixels(jvm, format, width, height, colors).await?)
    }
}

impl Objects<'_> {
    fn reference(&mut self, input: &mut Reader<'_>, class: &str) -> Result<Object> {
        let index = input.uint()?;
        let (object, root) = self.entries.get_mut(index).ok_or(Invalid)?;
        if index == 1 || object.instance.as_deref().is_some_and(|value| !self.jvm.is_instance(value, class)) {
            return Err(Invalid);
        }
        *root = false;
        Ok(object.clone())
    }

    async fn transform(&self, matrix: [f32; 16]) -> Result<Arc<dyn ClassInstance>> {
        let jvm = self.jvm;
        let transform = jvm.new_class("javax/microedition/m3g/Transform", "()V", ()).await?;
        let values = jvm.instantiate_array("F", 16).await?;
        jvm.store_array(&values, 0, matrix).await?;
        let _: () = jvm
            .invoke_virtual(&transform, "javax/microedition/m3g/Transform", "set", "([F)V", (values,))
            .await?;
        Ok(transform)
    }

    async fn parameters(&self, r: &mut Reader<'_>, count: usize) -> Result<Arc<dyn ClassInstance>> {
        let jvm = self.jvm;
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

    pub async fn construct(&mut self, tag: i32, r: &mut Reader<'_>) -> Result<Object> {
        let jvm = self.jvm;
        let class = match tag {
            1 => "javax/microedition/m3g/AnimationController",
            2 => "javax/microedition/m3g/AnimationTrack",
            3 => "javax/microedition/m3g/Appearance",
            4 => "javax/microedition/m3g/Background",
            5 => "javax/microedition/m3g/Camera",
            6 => "javax/microedition/m3g/CompositingMode",
            7 => "javax/microedition/m3g/Fog",
            8 => "javax/microedition/m3g/PolygonMode",
            9 => "javax/microedition/m3g/Group",
            10 => "javax/microedition/m3g/Image2D",
            11 => "javax/microedition/m3g/TriangleStripArray",
            12 => "javax/microedition/m3g/Light",
            13 => "javax/microedition/m3g/Material",
            14 => "javax/microedition/m3g/Mesh",
            15 => "javax/microedition/m3g/MorphingMesh",
            16 => "javax/microedition/m3g/SkinnedMesh",
            17 => "javax/microedition/m3g/Texture2D",
            18 => "javax/microedition/m3g/Sprite3D",
            19 => "javax/microedition/m3g/KeyframeSequence",
            20 => "javax/microedition/m3g/VertexArray",
            21 => "javax/microedition/m3g/VertexBuffer",
            22 => "javax/microedition/m3g/World",
            _ => {
                tracing::warn!("Skipping unsupported M3G object type {tag}");
                return Ok(Object::new(None));
            }
        };
        let id = r.uint()? as i32;
        let mut tracks = Vec::new();
        for _ in 0..r.uint()? {
            tracks.push(self.reference(r, "javax/microedition/m3g/AnimationTrack")?);
        }
        let count = r.uint()?;
        let parameters = if count != 0 { Some(self.parameters(r, count).await?) } else { None };

        // The superclass records precede the arguments needed by the concrete constructor.
        let node = matches!(tag, 5 | 9 | 12 | 14..=16 | 18 | 22);
        let transformable = node || tag == 17;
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
                self.reference(r, "javax/microedition/m3g/Node")?,
                z,
                self.reference(r, "javax/microedition/m3g/Node")?,
                y,
            ))
        } else {
            None
        };
        let object = match tag {
            2 => {
                let sequence = self.reference(r, "javax/microedition/m3g/KeyframeSequence")?;
                let controller = self.reference(r, "javax/microedition/m3g/AnimationController")?;
                let track = jvm
                    .new_class(class, "(Ljavax/microedition/m3g/KeyframeSequence;I)V", (sequence, r.uint()? as i32))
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
            10 => r.image(jvm).await?,
            11 => r.strip(jvm).await?,
            14..=16 => self.mesh(r, tag).await?,
            17 => {
                let image = self.reference(r, "javax/microedition/m3g/Image2D")?;
                jvm.new_class(class, "(Ljavax/microedition/m3g/Image2D;)V", (image,)).await?
            }
            18 => {
                let image = self.reference(r, "javax/microedition/m3g/Image2D")?;
                let appearance = self.reference(r, "javax/microedition/m3g/Appearance")?;
                let sprite = jvm
                    .new_class(
                        class,
                        "(ZLjavax/microedition/m3g/Image2D;Ljavax/microedition/m3g/Appearance;)V",
                        (r.boolean()?, image, appearance),
                    )
                    .await?;
                let crop = (r.uint()? as i32, r.uint()? as i32, r.uint()? as i32, r.uint()? as i32);
                let _: () = jvm.invoke_virtual(&sprite, class, "setCrop", "(IIII)V", crop).await?;
                sprite
            }
            19 => r.sequence(jvm).await?,
            20 => {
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
        for track in tracks {
            let _: () = jvm
                .invoke_virtual(
                    &object,
                    "javax/microedition/m3g/Object3D",
                    "addAnimationTrack",
                    "(Ljavax/microedition/m3g/AnimationTrack;)V",
                    (track,),
                )
                .await?;
        }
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
            let transform = self.transform(matrix).await?;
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
        self.properties(tag, class, &object, r).await?;
        Ok(object.into())
    }

    async fn mesh(&mut self, r: &mut Reader<'_>, tag: i32) -> Result<Arc<dyn ClassInstance>> {
        let jvm = self.jvm;
        let vertices = self.reference(r, "javax/microedition/m3g/VertexBuffer")?;
        let mut indices = Vec::new();
        let mut appearances = Vec::new();
        for _ in 0..r.uint()? {
            indices.push(self.reference(r, "javax/microedition/m3g/IndexBuffer")?);
            appearances.push(self.reference(r, "javax/microedition/m3g/Appearance")?);
        }
        let buffers = jvm.instantiate_array("Ljavax/microedition/m3g/IndexBuffer;", indices.len()).await?;
        jvm.store_array(&buffers, 0, indices).await?;
        let materials = jvm.instantiate_array("Ljavax/microedition/m3g/Appearance;", appearances.len()).await?;
        jvm.store_array(&materials, 0, appearances).await?;
        if tag == 15 {
            let mut targets = Vec::new();
            let mut weights = Vec::new();
            for _ in 0..r.uint()? {
                targets.push(self.reference(r, "javax/microedition/m3g/VertexBuffer")?);
                weights.push(r.float()?);
            }
            let array = jvm.instantiate_array("Ljavax/microedition/m3g/VertexBuffer;", targets.len()).await?;
            jvm.store_array(&array, 0, targets).await?;
            let mesh = jvm.new_class("javax/microedition/m3g/MorphingMesh",
                "(Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/IndexBuffer;[Ljavax/microedition/m3g/Appearance;)V",
                (vertices, array, buffers, materials)).await?;
            let values = jvm.instantiate_array("F", weights.len()).await?;
            jvm.store_array(&values, 0, weights).await?;
            let _: () = jvm
                .invoke_virtual(&mesh, "javax/microedition/m3g/MorphingMesh", "setWeights", "([F)V", (values,))
                .await?;
            return Ok(mesh);
        }
        if tag == 16 {
            let skeleton = self.reference(r, "javax/microedition/m3g/Group")?;
            let mesh = jvm.new_class("javax/microedition/m3g/SkinnedMesh",
                "(Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/IndexBuffer;[Ljavax/microedition/m3g/Appearance;Ljavax/microedition/m3g/Group;)V",
                (vertices, buffers, materials, skeleton)).await?;
            for _ in 0..r.uint()? {
                let bone = self.reference(r, "javax/microedition/m3g/Node")?;
                let first = r.uint()? as i32;
                let count = r.uint()? as i32;
                let weight = r.uint()? as i32;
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

    async fn properties(&mut self, tag: i32, class: &str, object: &Arc<dyn ClassInstance>, r: &mut Reader<'_>) -> Result<()> {
        let jvm = self.jvm;
        match tag {
            1 => {
                let speed = r.float()?;
                let weight = r.float()?;
                let interval = (r.uint()? as i32, r.uint()? as i32);
                let position = r.float()?;
                let time = r.uint()? as i32;
                let _: () = jvm.invoke_virtual(object, class, "setSpeed", "(FI)V", (speed, time)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setWeight", "(F)V", (weight,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setActiveInterval", "(II)V", interval).await?;
                let _: () = jvm.invoke_virtual(object, class, "setPosition", "(FI)V", (position, time)).await?;
            }
            3 => {
                let _: () = jvm.invoke_virtual(object, class, "setLayer", "(I)V", (r.byte()? as i8 as i32,)).await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setCompositingMode",
                        "(Ljavax/microedition/m3g/CompositingMode;)V",
                        (self.reference(r, "javax/microedition/m3g/CompositingMode")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setFog",
                        "(Ljavax/microedition/m3g/Fog;)V",
                        (self.reference(r, "javax/microedition/m3g/Fog")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setPolygonMode",
                        "(Ljavax/microedition/m3g/PolygonMode;)V",
                        (self.reference(r, "javax/microedition/m3g/PolygonMode")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setMaterial",
                        "(Ljavax/microedition/m3g/Material;)V",
                        (self.reference(r, "javax/microedition/m3g/Material")?,),
                    )
                    .await?;
                for unit in 0..r.uint()? {
                    let texture = self.reference(r, "javax/microedition/m3g/Texture2D")?;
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
            4 => {
                let _: () = jvm.invoke_virtual(object, class, "setColor", "(I)V", (r.rgba()?,)).await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setImage",
                        "(Ljavax/microedition/m3g/Image2D;)V",
                        (self.reference(r, "javax/microedition/m3g/Image2D")?,),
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
            5 => match r.byte()? {
                Camera::GENERIC => {
                    let transform = self.transform(r.matrix()?).await?;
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
            6 => {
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
            7 => {
                let _: () = jvm.invoke_virtual(object, class, "setColor", "(I)V", (r.rgb()?,)).await?;
                let mode = r.byte()?;
                let _: () = jvm.invoke_virtual(object, class, "setMode", "(I)V", (mode,)).await?;
                if mode == Fog::EXPONENTIAL {
                    let _: () = jvm.invoke_virtual(object, class, "setDensity", "(F)V", (r.float()?,)).await?;
                } else {
                    let _: () = jvm.invoke_virtual(object, class, "setLinear", "(FF)V", (r.float()?, r.float()?)).await?;
                }
            }
            8 => {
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
            9 | 22 => {
                for _ in 0..r.uint()? {
                    let child = self.reference(r, "javax/microedition/m3g/Node")?;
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
                if tag == 22 {
                    let camera = self.reference(r, "javax/microedition/m3g/Camera")?;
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
                            (self.reference(r, "javax/microedition/m3g/Background")?,),
                        )
                        .await?;
                }
            }
            12 => {
                let _: () = jvm
                    .invoke_virtual(object, class, "setAttenuation", "(FFF)V", (r.float()?, r.float()?, r.float()?))
                    .await?;
                let _: () = jvm.invoke_virtual(object, class, "setColor", "(I)V", (r.rgb()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setMode", "(I)V", (r.byte()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setIntensity", "(F)V", (r.float()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setSpotAngle", "(F)V", (r.float()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setSpotExponent", "(F)V", (r.float()?,)).await?;
            }
            13 => {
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
            17 => {
                let _: () = jvm.invoke_virtual(object, class, "setBlendColor", "(I)V", (r.rgb()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setBlending", "(I)V", (r.byte()?,)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setWrapping", "(II)V", (r.byte()?, r.byte()?)).await?;
                let _: () = jvm.invoke_virtual(object, class, "setFiltering", "(II)V", (r.byte()?, r.byte()?)).await?;
            }
            21 => {
                let _: () = jvm.invoke_virtual(object, class, "setDefaultColor", "(I)V", (r.rgba()?,)).await?;
                let positions = self.reference(r, "javax/microedition/m3g/VertexArray")?;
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
                        (self.reference(r, "javax/microedition/m3g/VertexArray")?,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        object,
                        class,
                        "setColors",
                        "(Ljavax/microedition/m3g/VertexArray;)V",
                        (self.reference(r, "javax/microedition/m3g/VertexArray")?,),
                    )
                    .await?;
                for unit in 0..r.uint()? {
                    let coords = self.reference(r, "javax/microedition/m3g/VertexArray")?;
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
