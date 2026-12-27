use glam::{Mat4, Vec3, Vec4};
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::{
    canvas::{ArgbPixel, PixelType},
    render::lighting::{Light as RenderLight, LightSource, Spot},
};
use wie_jvm_support::WieJvmContext;
use wie_m3g_core::lighting::LightMode;

// class javax.microedition.m3g.Light
#[java_class(name = "javax/microedition/m3g/Light", extends = "javax/microedition/m3g/Node", public)]
pub struct Light {
    #[field(public, static, final)]
    AMBIENT: i32,
    #[field(public, static, final)]
    DIRECTIONAL: i32,
    #[field(public, static, final)]
    OMNI: i32,
    #[field(public, static, final)]
    SPOT: i32,
    #[field(private)]
    mode: i32,
    #[field(private)]
    color: i32,
    #[field(private)]
    intensity: f32,
    #[field(private)]
    constantAttenuation: f32,
    #[field(private)]
    linearAttenuation: f32,
    #[field(private)]
    quadraticAttenuation: f32,
    #[field(private)]
    spotAngle: f32,
    #[field(private)]
    spotExponent: f32,
}

#[java_methods]
impl Light {
    const AMBIENT: i32 = LightMode::Ambient as i32;
    const DIRECTIONAL: i32 = LightMode::Directional as i32;
    const OMNI: i32 = LightMode::Omni as i32;
    const SPOT: i32 = LightMode::Spot as i32;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Light::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Light", "AMBIENT", "I", Self::AMBIENT)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Light", "DIRECTIONAL", "I", Self::DIRECTIONAL)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Light", "OMNI", "I", Self::OMNI).await?;
        jvm.put_static_field("javax/microedition/m3g/Light", "SPOT", "I", Self::SPOT).await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Light::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Node", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Light", "mode", "I", Self::DIRECTIONAL)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Light", "color", "I", 0xffffff).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Light", "intensity", "F", 1.0f32).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Light", "constantAttenuation", "F", 1.0f32)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Light", "spotAngle", "F", 45.0f32).await?;
        Ok(())
    }

    #[method(public)]
    async fn set_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Light::setMode({this:?}, {value})");

        if LightMode::try_from(value).is_err() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "mode").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Light", "mode", "I", value).await
    }

    #[method(public)]
    async fn get_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Light::getMode({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Light", "mode", "I").await
    }

    #[method(public)]
    async fn set_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Light::setColor({this:?}, {value})");

        jvm.put_field(&this, "javax/microedition/m3g/Light", "color", "I", value & 0xffffff).await
    }

    #[method(public)]
    async fn get_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Light::getColor({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Light", "color", "I").await
    }

    #[method(public)]
    async fn set_intensity(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Light::setIntensity({this:?}, {value})");

        jvm.put_field(&this, "javax/microedition/m3g/Light", "intensity", "F", value).await
    }

    #[method(public)]
    async fn get_intensity(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Light::getIntensity({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Light", "intensity", "F").await
    }

    #[method(public)]
    async fn set_spot_angle(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Light::setSpotAngle({this:?}, {value})");

        if !(0.0..=90.0).contains(&value) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "spotAngle").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Light", "spotAngle", "F", value).await
    }

    #[method(public)]
    async fn get_spot_angle(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Light::getSpotAngle({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Light", "spotAngle", "F").await
    }

    #[method(public)]
    async fn set_spot_exponent(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Light::setSpotExponent({this:?}, {value})");

        if !(0.0..=128.0).contains(&value) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "spotExponent").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Light", "spotExponent", "F", value).await
    }

    #[method(public)]
    async fn get_spot_exponent(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Light::getSpotExponent({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Light", "spotExponent", "F").await
    }

    #[method(public)]
    async fn set_attenuation(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        constant: f32,
        linear: f32,
        quadratic: f32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Light::setAttenuation({this:?}, {constant}, {linear}, {quadratic})");

        if constant < 0.0 || linear < 0.0 || quadratic < 0.0 || (constant == 0.0 && linear == 0.0 && quadratic == 0.0) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "attenuation").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Light", "constantAttenuation", "F", constant)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Light", "linearAttenuation", "F", linear)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Light", "quadraticAttenuation", "F", quadratic)
            .await
    }

    #[method(public)]
    async fn get_constant_attenuation(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Light::getConstantAttenuation({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Light", "constantAttenuation", "F").await
    }

    #[method(public)]
    async fn get_linear_attenuation(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Light::getLinearAttenuation({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Light", "linearAttenuation", "F").await
    }

    #[method(public)]
    async fn get_quadratic_attenuation(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Light::getQuadraticAttenuation({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Light", "quadraticAttenuation", "F").await
    }

    pub async fn light(jvm: &Jvm, this: &ClassInstanceRef<Self>, model_view: Mat4) -> JvmResult<RenderLight> {
        let mode: i32 = jvm.get_field(this, "javax/microedition/m3g/Light", "mode", "I").await?;
        let rgb: i32 = jvm.get_field(this, "javax/microedition/m3g/Light", "color", "I").await?;
        let intensity: f32 = jvm.get_field(this, "javax/microedition/m3g/Light", "intensity", "F").await?;
        let axis = model_view.z_axis.truncate().normalize_or_zero();
        let source = match LightMode::try_from(mode).unwrap_or(LightMode::Omni) {
            LightMode::Ambient => LightSource::Ambient,
            LightMode::Directional => LightSource::Directional { toward_light: axis },
            mode @ (LightMode::Omni | LightMode::Spot) => {
                let spot = if mode == LightMode::Spot {
                    let angle: f32 = jvm.get_field(this, "javax/microedition/m3g/Light", "spotAngle", "F").await?;
                    Some(Spot {
                        direction: -axis,
                        cutoff_cos: libm::cosf(angle.to_radians()).max(0.0),
                        exponent: jvm.get_field(this, "javax/microedition/m3g/Light", "spotExponent", "F").await?,
                    })
                } else {
                    None
                };
                LightSource::Point {
                    position: model_view.w_axis.truncate(),
                    attenuation: Vec3::new(
                        jvm.get_field(this, "javax/microedition/m3g/Light", "constantAttenuation", "F").await?,
                        jvm.get_field(this, "javax/microedition/m3g/Light", "linearAttenuation", "F").await?,
                        jvm.get_field(this, "javax/microedition/m3g/Light", "quadraticAttenuation", "F").await?,
                    ),
                    spot,
                }
            }
        };
        Ok(RenderLight {
            source,
            intensity: Vec4::from(ArgbPixel::to_color(rgb as u32)).truncate() * intensity,
        })
    }
}
