use alloc::vec::Vec;

use glam::Vec3;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::rasterizer::TEXTURE_UNITS;
use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::VertexArray;

// class javax.microedition.m3g.VertexBuffer
#[java_class(name = "javax/microedition/m3g/VertexBuffer", extends = "javax/microedition/m3g/Object3D", public)]
pub struct VertexBuffer {
    #[field(private)]
    attributes: ClassInstanceRef<Array<VertexArray>>,
    #[field(private)]
    scaleBias: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    defaultColor: i32,
}

#[java_methods]
impl VertexBuffer {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexBuffer::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        let attributes = jvm.instantiate_array("Ljavax/microedition/m3g/VertexArray;", TEXTURE_UNITS + 1).await?;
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

    // Texture slots use their unit index. Positions occupy the remaining slot.
    pub const POSITION: usize = TEXTURE_UNITS;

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
        if components != 3 && (slot == Self::POSITION || components != 2) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "component count").await);
        }
        let count: i32 = jvm.get_field(&attribute, "javax/microedition/m3g/VertexArray", "count", "I").await?;
        let arrays: Vec<ClassInstanceRef<VertexArray>> = jvm.load_array(&attributes, 0, TEXTURE_UNITS + 1).await?;
        for (i, array) in arrays.iter().enumerate() {
            if i != slot && !array.is_null() && jvm.get_field::<i32>(array, "javax/microedition/m3g/VertexArray", "count", "I").await? != count {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "vertex count").await);
            }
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

    pub async fn attribute(jvm: &Jvm, this: &ClassInstanceRef<Self>, slot: usize) -> JvmResult<Option<Vec<Vec3>>> {
        let attributes: ClassInstanceRef<Array<VertexArray>> = jvm
            .get_field(
                this,
                "javax/microedition/m3g/VertexBuffer",
                "attributes",
                "[Ljavax/microedition/m3g/VertexArray;",
            )
            .await?;
        let array: ClassInstanceRef<VertexArray> = jvm.load_array(&attributes, slot, 1).await?.remove(0);
        if array.is_null() {
            return Ok(None);
        }
        let scale_bias: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/VertexBuffer", "scaleBias", "[F").await?;
        let params: Vec<f32> = jvm.load_array(&scale_bias, slot * 4, 4).await?;
        Ok(Some(VertexArray::decode(jvm, &array, params[0], Vec3::from_slice(&params[1..])).await?))
    }
}
