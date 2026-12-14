use alloc::vec::Vec;

use glam::{Vec3, Vec4};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::texture::TEXTURE_UNITS;
use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{MorphTarget, VertexArray};

// class javax.microedition.m3g.VertexBuffer
#[java_class(name = "javax/microedition/m3g/VertexBuffer", extends = "javax/microedition/m3g/Object3D", public)]
pub struct VertexBuffer {
    #[field(private)]
    attributes: ClassInstanceRef<Array<VertexArray>>,
    // [scale, bias x, bias y, bias z] for each texture coordinate slot and the position slot.
    #[field(private)]
    scaleBias: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    defaultColor: i32,
}

#[java_methods]
impl VertexBuffer {
    pub const POSITION: usize = TEXTURE_UNITS;
    pub const NORMAL: usize = Self::POSITION + 1;
    pub const COLOR: usize = Self::NORMAL + 1;

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        let attributes = jvm.instantiate_array("Ljavax/microedition/m3g/VertexArray;", Self::COLOR + 1).await?;
        let params = jvm.instantiate_array("F", 4 * (TEXTURE_UNITS + 1)).await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/VertexBuffer",
            "attributes",
            "[Ljavax/microedition/m3g/VertexArray;",
            attributes,
        )
        .await?;
        jvm.put_field(&this, "javax/microedition/m3g/VertexBuffer", "scaleBias", "[F", params)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/VertexBuffer", "defaultColor", "I", -1).await
    }

    #[method(public)]
    async fn set_positions(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        positions: ClassInstanceRef<VertexArray>,
        scale: f32,
        bias: ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::setPositions({this:?}, {positions:?}, {scale}, {bias:?})");

        Self::set_attribute(jvm, &this, Self::POSITION, positions, scale, bias).await
    }

    #[method(public)]
    async fn set_tex_coords(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        tex_coords: ClassInstanceRef<VertexArray>,
        scale: f32,
        bias: ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::setTexCoords({this:?}, {index}, {tex_coords:?}, {scale}, {bias:?})");

        if index as usize >= TEXTURE_UNITS {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "texture unit").await);
        }
        Self::set_attribute(jvm, &this, index as usize, tex_coords, scale, bias).await
    }

    #[method(public)]
    async fn set_default_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, argb: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::setDefaultColor({this:?}, {argb})");

        jvm.put_field(&this, "javax/microedition/m3g/VertexBuffer", "defaultColor", "I", argb)
            .await
    }

    #[method(public)]
    async fn set_normals(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, array: ClassInstanceRef<VertexArray>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::setNormals({this:?}, {array:?})");

        Self::set_attribute(jvm, &this, Self::NORMAL, array, 1.0, ClassInstanceRef::new(None)).await
    }

    #[method(public)]
    async fn get_normals(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<VertexArray>> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::getNormals({this:?})");

        Self::array(jvm, &this, Self::NORMAL).await
    }

    #[method(public)]
    async fn set_colors(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, array: ClassInstanceRef<VertexArray>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::setColors({this:?}, {array:?})");

        Self::set_attribute(jvm, &this, Self::COLOR, array, 1.0, ClassInstanceRef::new(None)).await
    }

    #[method(public)]
    async fn get_colors(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<VertexArray>> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::getColors({this:?})");

        Self::array(jvm, &this, Self::COLOR).await
    }

    async fn set_attribute(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        slot: usize,
        attribute: ClassInstanceRef<VertexArray>,
        scale: f32,
        bias: ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<()> {
        let attributes: ClassInstanceRef<Array<VertexArray>> = jvm
            .get_field(
                this,
                "javax/microedition/m3g/VertexBuffer",
                "attributes",
                "[Ljavax/microedition/m3g/VertexArray;",
            )
            .await?;
        if attribute.is_null() {
            return jvm.store_array(&attributes, slot, [attribute]).await;
        }
        let components: i32 = jvm.get_field(&attribute, "javax/microedition/m3g/VertexArray", "components", "I").await?;
        let valid = match slot {
            Self::COLOR => {
                matches!(components, 3 | 4)
                    && jvm
                        .get_field::<i32>(&attribute, "javax/microedition/m3g/VertexArray", "componentSize", "I")
                        .await?
                        == 1
            }
            Self::POSITION | Self::NORMAL => components == 3,
            _ => matches!(components, 2 | 3),
        };
        if !valid {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "component count").await);
        }
        let count: i32 = jvm.get_field(&attribute, "javax/microedition/m3g/VertexArray", "count", "I").await?;
        let arrays: Vec<ClassInstanceRef<VertexArray>> = jvm.load_array(&attributes, 0, Self::COLOR + 1).await?;
        for (i, array) in arrays.iter().enumerate() {
            if i != slot && !array.is_null() && jvm.get_field::<i32>(array, "javax/microedition/m3g/VertexArray", "count", "I").await? != count {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "vertex count").await);
            }
        }
        if matches!(slot, Self::NORMAL | Self::COLOR) {
            return jvm.store_array(&attributes, slot, [attribute]).await;
        }
        let mut params = [scale, 0.0, 0.0, 0.0];
        if !bias.is_null() {
            if jvm.array_length(&bias).await? < components as usize {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "bias length").await);
            }
            let values: Vec<f32> = jvm.load_array(&bias, 0, components as usize).await?;
            params[1..=components as usize].copy_from_slice(&values);
        }
        let scale_bias: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/VertexBuffer", "scaleBias", "[F").await?;
        jvm.store_array(&scale_bias, slot * 4, params).await?;
        jvm.store_array(&attributes, slot, [attribute]).await
    }

    pub async fn array(jvm: &Jvm, this: &ClassInstanceRef<Self>, slot: usize) -> JvmResult<ClassInstanceRef<VertexArray>> {
        let attributes: ClassInstanceRef<Array<VertexArray>> = jvm
            .get_field(
                this,
                "javax/microedition/m3g/VertexBuffer",
                "attributes",
                "[Ljavax/microedition/m3g/VertexArray;",
            )
            .await?;
        Ok(jvm.load_array(&attributes, slot, 1).await?.remove(0))
    }

    pub async fn colors(jvm: &Jvm, this: &ClassInstanceRef<Self>, targets: &[MorphTarget]) -> JvmResult<Option<Vec<Vec4>>> {
        let array = Self::array(jvm, this, Self::COLOR).await?;
        if array.is_null() {
            return Ok(None);
        }
        let mut colors = Self::decode_colors(jvm, &array).await?;
        // All morph targets have the same arrays, so the first one tells whether this slot morphs.
        if targets.first().is_some_and(|target| !target.arrays[Self::COLOR].is_null()) {
            let base = colors.clone();
            for target in targets {
                let values = Self::decode_colors(jvm, &target.arrays[Self::COLOR]).await?;
                for ((color, original), value) in colors.iter_mut().zip(&base).zip(values) {
                    *color += target.weight * (value - *original);
                }
            }
        }
        Ok(Some(colors))
    }

    async fn decode_colors(jvm: &Jvm, array: &ClassInstanceRef<VertexArray>) -> JvmResult<Vec<Vec4>> {
        let components: i32 = jvm.get_field(array, "javax/microedition/m3g/VertexArray", "components", "I").await?;
        let data: ClassInstanceRef<Array<i16>> = jvm.get_field(array, "javax/microedition/m3g/VertexArray", "values", "[S").await?;
        let values: Vec<i16> = jvm.load_array(&data, 0, jvm.array_length(&data).await?).await?;
        Ok(values
            .chunks_exact(components as usize)
            .map(|v| {
                Vec4::new(
                    v[0] as u8 as f32,
                    v[1] as u8 as f32,
                    v[2] as u8 as f32,
                    v.get(3).copied().unwrap_or(255) as u8 as f32,
                ) / 255.0
            })
            .collect())
    }

    pub async fn attribute(jvm: &Jvm, this: &ClassInstanceRef<Self>, slot: usize, targets: &[MorphTarget]) -> JvmResult<Option<Vec<Vec3>>> {
        let array = Self::array(jvm, this, slot).await?;
        if array.is_null() {
            return Ok(None);
        }
        let mut values = VertexArray::decode(jvm, &array).await?;
        // All morph targets have the same arrays, so the first one tells whether this slot morphs.
        if targets.first().is_some_and(|target| !target.arrays[slot].is_null()) {
            let base = values.clone();
            for target in targets {
                let coords = VertexArray::decode(jvm, &target.arrays[slot]).await?;
                for ((coord, original), value) in values.iter_mut().zip(&base).zip(coords) {
                    *coord += target.weight * (value - *original);
                }
            }
        }
        let (scale, bias) = if slot == Self::NORMAL {
            let size: i32 = jvm.get_field(&array, "javax/microedition/m3g/VertexArray", "componentSize", "I").await?;
            // Both endpoints of the signed integer range map exactly to -1 and +1.
            let range = if size == 1 { u8::MAX as f32 } else { u16::MAX as f32 };
            (2.0 / range, Vec3::splat(1.0 / range))
        } else {
            let scale_bias: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/VertexBuffer", "scaleBias", "[F").await?;
            let params: Vec<f32> = jvm.load_array(&scale_bias, slot * 4, 4).await?;
            (params[0], Vec3::from_slice(&params[1..]))
        };
        for value in &mut values {
            *value = *value * scale + bias;
        }
        Ok(Some(values))
    }

    #[method(public)]
    async fn get_vertex_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::getVertexCount({this:?})");

        for slot in 0..=Self::COLOR {
            let array = Self::array(jvm, &this, slot).await?;
            if !array.is_null() {
                return jvm.get_field(&array, "javax/microedition/m3g/VertexArray", "count", "I").await;
            }
        }
        Ok(0)
    }

    #[method(public)]
    async fn get_default_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::getDefaultColor({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/VertexBuffer", "defaultColor", "I").await
    }

    #[method(public)]
    async fn get_tex_coords(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        scale_bias: ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<ClassInstanceRef<VertexArray>> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::getTexCoords({this:?}, {index}, {scale_bias:?})");

        if index as usize >= TEXTURE_UNITS {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "texture unit").await);
        }
        let array = Self::array(jvm, &this, index as usize).await?;
        if !array.is_null() && !scale_bias.is_null() {
            let components: i32 = jvm.get_field(&array, "javax/microedition/m3g/VertexArray", "components", "I").await?;
            Self::write_scale_bias(jvm, &this, index as usize, &scale_bias, components as usize + 1).await?;
        }
        Ok(array)
    }

    async fn write_scale_bias(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        slot: usize,
        scale_bias: &ClassInstanceRef<Array<f32>>,
        count: usize,
    ) -> JvmResult<()> {
        if jvm.array_length(scale_bias).await? < count {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "scale and bias length").await);
        }
        let data: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/VertexBuffer", "scaleBias", "[F").await?;
        let values: Vec<f32> = jvm.load_array(&data, slot * 4, count).await?;
        jvm.store_array(scale_bias, 0, values).await
    }

    #[method(public)]
    async fn get_positions(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        scale_bias: ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<ClassInstanceRef<VertexArray>> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::getPositions({this:?}, {scale_bias:?})");

        if !scale_bias.is_null() {
            Self::write_scale_bias(jvm, &this, Self::POSITION, &scale_bias, 4).await?;
        }
        Self::array(jvm, &this, Self::POSITION).await
    }
}
