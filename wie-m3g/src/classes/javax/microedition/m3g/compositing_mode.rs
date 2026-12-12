use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::rasterizer::{BlendFactor, FragmentState};
use wie_jvm_support::WieJvmContext;

// class javax.microedition.m3g.CompositingMode
#[java_class(name = "javax/microedition/m3g/CompositingMode", extends = "javax/microedition/m3g/Object3D", public)]
pub struct CompositingMode {
    #[field(public, static, final)]
    ALPHA: i32,
    #[field(public, static, final)]
    ALPHA_ADD: i32,
    #[field(public, static, final)]
    MODULATE: i32,
    #[field(public, static, final)]
    MODULATE_X2: i32,
    #[field(public, static, final)]
    REPLACE: i32,
    #[field(private)]
    offsetFactor: f32,
    #[field(private)]
    offsetUnits: f32,
    #[field(private)]
    blending: i32,
    #[field(private)]
    alphaThreshold: f32,
    #[field(private)]
    colorWrite: bool,
    #[field(private)]
    alphaWrite: bool,
    #[field(private)]
    depthWrite: bool,
    #[field(private)]
    depthTest: bool,
}

#[java_methods]
impl CompositingMode {
    const ALPHA: i32 = 64;
    const ALPHA_ADD: i32 = 65;
    const MODULATE: i32 = 66;
    const MODULATE_X2: i32 = 67;
    const REPLACE: i32 = 68;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/CompositingMode", "ALPHA", "I", Self::ALPHA)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/CompositingMode", "ALPHA_ADD", "I", Self::ALPHA_ADD)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/CompositingMode", "MODULATE", "I", Self::MODULATE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/CompositingMode", "MODULATE_X2", "I", Self::MODULATE_X2)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/CompositingMode", "REPLACE", "I", Self::REPLACE)
            .await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "blending", "I", Self::REPLACE)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "colorWrite", "Z", true)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "alphaWrite", "Z", true)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "depthWrite", "Z", true)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "depthTest", "Z", true)
            .await
    }

    #[method(public)]
    async fn set_blending(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, mode: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::setBlending({this:?}, {mode})");

        if !matches!(mode, Self::ALPHA | Self::ALPHA_ADD | Self::MODULATE | Self::MODULATE_X2 | Self::REPLACE) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "blending mode").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "blending", "I", mode)
            .await
    }

    #[method(public)]
    async fn set_alpha_threshold(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, threshold: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::setAlphaThreshold({this:?}, {threshold})");

        if !(0.0..=1.0).contains(&threshold) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "alpha threshold").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "alphaThreshold", "F", threshold)
            .await
    }

    #[method(public)]
    async fn set_color_write_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enable: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::setColorWriteEnable({this:?}, {enable})");

        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "colorWrite", "Z", enable)
            .await
    }

    #[method(public)]
    async fn set_alpha_write_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enable: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::setAlphaWriteEnable({this:?}, {enable})");

        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "alphaWrite", "Z", enable)
            .await
    }

    #[method(public)]
    async fn set_depth_write_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enable: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::setDepthWriteEnable({this:?}, {enable})");

        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "depthWrite", "Z", enable)
            .await
    }

    #[method(public)]
    async fn set_depth_test_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enable: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::setDepthTestEnable({this:?}, {enable})");

        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "depthTest", "Z", enable)
            .await
    }

    #[method(public)]
    async fn set_depth_offset(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, factor: f32, units: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::setDepthOffset({this:?}, {factor}, {units})");

        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "offsetFactor", "F", factor)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/CompositingMode", "offsetUnits", "F", units)
            .await
    }

    pub async fn state(jvm: &Jvm, mode: &ClassInstanceRef<Self>) -> JvmResult<FragmentState> {
        if mode.is_null() {
            return Ok(FragmentState::default());
        }
        let blending: i32 = jvm.get_field(mode, "javax/microedition/m3g/CompositingMode", "blending", "I").await?;
        let blend = match blending {
            Self::ALPHA => (BlendFactor::SourceAlpha, BlendFactor::OneMinusSourceAlpha),
            Self::ALPHA_ADD => (BlendFactor::SourceAlpha, BlendFactor::One),
            Self::MODULATE => (BlendFactor::DestinationColor, BlendFactor::Zero),
            Self::MODULATE_X2 => (BlendFactor::DestinationColor, BlendFactor::SourceColor),
            _ => (BlendFactor::One, BlendFactor::Zero),
        };
        Ok(FragmentState {
            blend,
            depth_offset: (
                jvm.get_field(mode, "javax/microedition/m3g/CompositingMode", "offsetFactor", "F").await?,
                jvm.get_field(mode, "javax/microedition/m3g/CompositingMode", "offsetUnits", "F").await?,
            ),
            alpha_threshold: jvm
                .get_field(mode, "javax/microedition/m3g/CompositingMode", "alphaThreshold", "F")
                .await?,
            color_write: jvm.get_field(mode, "javax/microedition/m3g/CompositingMode", "colorWrite", "Z").await?,
            alpha_write: jvm.get_field(mode, "javax/microedition/m3g/CompositingMode", "alphaWrite", "Z").await?,
            depth_write: jvm.get_field(mode, "javax/microedition/m3g/CompositingMode", "depthWrite", "Z").await?,
            depth_test: jvm.get_field(mode, "javax/microedition/m3g/CompositingMode", "depthTest", "Z").await?,
            ..Default::default()
        })
    }

    #[method(public)]
    async fn get_blending(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::getBlending({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/CompositingMode", "blending", "I").await
    }

    #[method(public)]
    async fn get_alpha_threshold(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::getAlphaThreshold({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/CompositingMode", "alphaThreshold", "F")
            .await
    }

    #[method(public)]
    async fn is_alpha_write_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::isAlphaWriteEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/CompositingMode", "alphaWrite", "Z").await
    }

    #[method(public)]
    async fn is_color_write_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::isColorWriteEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/CompositingMode", "colorWrite", "Z").await
    }

    #[method(public)]
    async fn is_depth_write_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::isDepthWriteEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/CompositingMode", "depthWrite", "Z").await
    }

    #[method(public)]
    async fn is_depth_test_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::isDepthTestEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/CompositingMode", "depthTest", "Z").await
    }

    #[method(public)]
    async fn get_depth_offset_factor(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::getDepthOffsetFactor({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/CompositingMode", "offsetFactor", "F").await
    }

    #[method(public)]
    async fn get_depth_offset_units(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.CompositingMode::getDepthOffsetUnits({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/CompositingMode", "offsetUnits", "F").await
    }
}
