use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::{fragment::FragmentState, vertex::VertexState};
use wie_jvm_support::WieJvmContext;
use wie_m3g_core::polygon::{Culling, Shading, Winding};

// class javax.microedition.m3g.PolygonMode
#[java_class(name = "javax/microedition/m3g/PolygonMode", extends = "javax/microedition/m3g/Object3D", public)]
pub struct PolygonMode {
    #[field(public, static, final)]
    CULL_BACK: i32,
    #[field(public, static, final)]
    CULL_FRONT: i32,
    #[field(public, static, final)]
    CULL_NONE: i32,
    #[field(public, static, final)]
    SHADE_FLAT: i32,
    #[field(public, static, final)]
    SHADE_SMOOTH: i32,
    #[field(public, static, final)]
    WINDING_CCW: i32,
    #[field(public, static, final)]
    WINDING_CW: i32,
    #[field(private)]
    culling: i32,
    #[field(private)]
    shading: i32,
    #[field(private)]
    winding: i32,
    #[field(private)]
    twoSidedLighting: bool,
    #[field(private)]
    localCameraLighting: bool,
    #[field(private)]
    perspectiveCorrection: bool,
}

#[java_methods]
impl PolygonMode {
    const CULL_BACK: i32 = Culling::Back as i32;
    const CULL_FRONT: i32 = Culling::Front as i32;
    const CULL_NONE: i32 = Culling::None as i32;
    const SHADE_FLAT: i32 = Shading::Flat as i32;
    const SHADE_SMOOTH: i32 = Shading::Smooth as i32;
    const WINDING_CCW: i32 = Winding::CounterClockwise as i32;
    const WINDING_CW: i32 = Winding::Clockwise as i32;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/PolygonMode", "CULL_BACK", "I", Self::CULL_BACK)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/PolygonMode", "CULL_FRONT", "I", Self::CULL_FRONT)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/PolygonMode", "CULL_NONE", "I", Self::CULL_NONE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/PolygonMode", "SHADE_FLAT", "I", Self::SHADE_FLAT)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/PolygonMode", "SHADE_SMOOTH", "I", Self::SHADE_SMOOTH)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/PolygonMode", "WINDING_CCW", "I", Self::WINDING_CCW)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/PolygonMode", "WINDING_CW", "I", Self::WINDING_CW)
            .await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/PolygonMode", "culling", "I", Self::CULL_BACK)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/PolygonMode", "shading", "I", Self::SHADE_SMOOTH)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/PolygonMode", "winding", "I", Self::WINDING_CCW)
            .await?;
        Ok(())
    }

    #[method(public)]
    async fn set_culling(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::setCulling({this:?}, {value})");

        if Culling::try_from(value).is_err() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "culling").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/PolygonMode", "culling", "I", value).await
    }

    #[method(public)]
    async fn get_culling(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::getCulling({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/PolygonMode", "culling", "I").await
    }

    #[method(public)]
    async fn set_shading(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::setShading({this:?}, {value})");

        if Shading::try_from(value).is_err() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "shading").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/PolygonMode", "shading", "I", value).await
    }

    #[method(public)]
    async fn get_shading(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::getShading({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/PolygonMode", "shading", "I").await
    }

    #[method(public)]
    async fn set_winding(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::setWinding({this:?}, {value})");

        if Winding::try_from(value).is_err() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "winding").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/PolygonMode", "winding", "I", value).await
    }

    #[method(public)]
    async fn get_winding(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::getWinding({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/PolygonMode", "winding", "I").await
    }

    #[method(public)]
    async fn set_two_sided_lighting_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::setTwoSidedLightingEnable({this:?}, {value})");

        jvm.put_field(&this, "javax/microedition/m3g/PolygonMode", "twoSidedLighting", "Z", value)
            .await
    }

    #[method(public)]
    async fn is_two_sided_lighting_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::isTwoSidedLightingEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/PolygonMode", "twoSidedLighting", "Z").await
    }

    #[method(public)]
    async fn set_local_camera_lighting_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::setLocalCameraLightingEnable({this:?}, {value})");

        jvm.put_field(&this, "javax/microedition/m3g/PolygonMode", "localCameraLighting", "Z", value)
            .await
    }

    #[method(public)]
    async fn is_local_camera_lighting_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::isLocalCameraLightingEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/PolygonMode", "localCameraLighting", "Z")
            .await
    }

    #[method(public)]
    async fn set_perspective_correction_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::setPerspectiveCorrectionEnable({this:?}, {value})");

        jvm.put_field(&this, "javax/microedition/m3g/PolygonMode", "perspectiveCorrection", "Z", value)
            .await
    }

    #[method(public)]
    async fn is_perspective_correction_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.PolygonMode::isPerspectiveCorrectionEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/PolygonMode", "perspectiveCorrection", "Z")
            .await
    }

    pub async fn apply(jvm: &Jvm, this: &ClassInstanceRef<Self>, vertex: &mut VertexState, fragment: &mut FragmentState) -> JvmResult<()> {
        let culling: i32 = jvm.get_field(this, "javax/microedition/m3g/PolygonMode", "culling", "I").await?;
        let winding: i32 = jvm.get_field(this, "javax/microedition/m3g/PolygonMode", "winding", "I").await?;
        let shading: i32 = jvm.get_field(this, "javax/microedition/m3g/PolygonMode", "shading", "I").await?;
        fragment.cull = Culling::try_from(culling).unwrap_or(Culling::Back).into();
        fragment.clockwise = Winding::try_from(winding).unwrap_or(Winding::CounterClockwise) == Winding::Clockwise;
        vertex.flat = Shading::try_from(shading).unwrap_or(Shading::Smooth) == Shading::Flat;
        vertex.local_viewer = jvm
            .get_field(this, "javax/microedition/m3g/PolygonMode", "localCameraLighting", "Z")
            .await?;
        vertex.two_sided = jvm.get_field(this, "javax/microedition/m3g/PolygonMode", "twoSidedLighting", "Z").await?;
        Ok(())
    }
}
