use glam::Vec4;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::{
    canvas::{ArgbPixel, PixelType},
    render::rasterizer::{Falloff, Fog as RenderFog},
};
use wie_jvm_support::WieJvmContext;

// class javax.microedition.m3g.Fog
#[java_class(name = "javax/microedition/m3g/Fog", extends = "javax/microedition/m3g/Object3D", public)]
pub struct Fog {
    #[field(public, static, final)]
    EXPONENTIAL: i32,
    #[field(public, static, final)]
    LINEAR: i32,
    #[field(private)]
    mode: i32,
    #[field(private)]
    density: f32,
    #[field(private)]
    color: i32,
    #[field(private)]
    nearDistance: f32,
    #[field(private)]
    farDistance: f32,
}

#[java_methods]
impl Fog {
    pub const EXPONENTIAL: i32 = 80;
    const LINEAR: i32 = 81;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Fog::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Fog", "EXPONENTIAL", "I", Self::EXPONENTIAL)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Fog", "LINEAR", "I", Self::LINEAR).await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Fog::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Fog", "mode", "I", Self::LINEAR).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Fog", "density", "F", 1.0f32).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Fog", "farDistance", "F", 1.0f32).await?;
        Ok(())
    }

    #[method(public)]
    async fn set_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Fog::setMode({this:?}, {value})");

        if !matches!(value, Self::LINEAR | Self::EXPONENTIAL) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "mode").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Fog", "mode", "I", value).await
    }

    #[method(public)]
    async fn get_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Fog::getMode({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Fog", "mode", "I").await
    }

    #[method(public)]
    async fn set_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Fog::setColor({this:?}, {value})");

        jvm.put_field(&this, "javax/microedition/m3g/Fog", "color", "I", value & 0xffffff).await
    }

    #[method(public)]
    async fn get_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Fog::getColor({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Fog", "color", "I").await
    }

    #[method(public)]
    async fn set_density(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Fog::setDensity({this:?}, {value})");

        if value < 0.0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "density").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Fog", "density", "F", value).await
    }

    #[method(public)]
    async fn get_density(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Fog::getDensity({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Fog", "density", "F").await
    }

    #[method(public)]
    async fn set_linear(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, near: f32, far: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Fog::setLinear({this:?}, {near}, {far})");

        jvm.put_field(&this, "javax/microedition/m3g/Fog", "nearDistance", "F", near).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Fog", "farDistance", "F", far).await
    }

    #[method(public)]
    async fn get_near_distance(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Fog::getNearDistance({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Fog", "nearDistance", "F").await
    }

    #[method(public)]
    async fn get_far_distance(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Fog::getFarDistance({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Fog", "farDistance", "F").await
    }

    pub async fn fog(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<RenderFog> {
        let rgb: i32 = jvm.get_field(this, "javax/microedition/m3g/Fog", "color", "I").await?;
        let mode: i32 = jvm.get_field(this, "javax/microedition/m3g/Fog", "mode", "I").await?;
        let falloff = if mode == Self::LINEAR {
            Falloff::Linear {
                near: jvm.get_field(this, "javax/microedition/m3g/Fog", "nearDistance", "F").await?,
                far: jvm.get_field(this, "javax/microedition/m3g/Fog", "farDistance", "F").await?,
            }
        } else {
            Falloff::Exponential {
                density: jvm.get_field(this, "javax/microedition/m3g/Fog", "density", "F").await?,
            }
        };
        Ok(RenderFog {
            color: Vec4::from(ArgbPixel::to_color(rgb as u32)).truncate(),
            falloff,
        })
    }
}
