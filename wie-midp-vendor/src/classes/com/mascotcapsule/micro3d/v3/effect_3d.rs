use bytemuck::Zeroable;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::{
    fixed::{Fixed, FixedVector},
    scene::{Effect, EnvironmentAttribute},
};

use crate::classes::com::mascotcapsule::micro3d::v3::Light;

// class com.mascotcapsule.micro3d.v3.Effect3D
#[java_class(name = "com/mascotcapsule/micro3d/v3/Effect3D", public)]
pub struct Effect3D {
    // Null for no light.
    #[field(private)]
    light: ClassInstanceRef<Light>,
    #[field(private)]
    transparency: bool,
}

#[java_methods]
impl Effect3D {
    const NORMAL_SHADING: i32 = 0;
    const TOON_SHADING: i32 = 1;

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        // No light, normal shading, semi-transparency enabled (Effect3D()).
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Effect3D", "transparency", "Z", true)
            .await
    }

    #[method(public, final)]
    async fn set_shading_type(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, shading: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::setShadingType({this:?}, {shading})");

        if !matches!(shading, Self::NORMAL_SHADING | Self::TOON_SHADING) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "shading").await);
        }
        if shading == Self::TOON_SHADING {
            tracing::warn!("stub toon shading is drawn as normal shading");
        }
        Ok(())
    }

    #[method(public, final)]
    async fn set_light(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, light: ClassInstanceRef<Light>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::setLight({this:?}, {light:?})");

        // The effect keeps the reference, as FigureLayout keeps its transform.
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Effect3D",
            "light",
            "Lcom/mascotcapsule/micro3d/v3/Light;",
            light,
        )
        .await
    }

    pub async fn effect(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Effect> {
        let transparency: bool = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Effect3D", "transparency", "Z").await?;
        let light: ClassInstanceRef<Light> = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/Effect3D",
                "light",
                "Lcom/mascotcapsule/micro3d/v3/Light;",
            )
            .await?;
        let lit = !light.is_null();
        // Without a light nothing is lit, so the light terms are unused.
        let (ambient, light) = if lit {
            Light::terms(jvm, &light).await?
        } else {
            (Fixed(0), FixedVector::zeroed())
        };
        let mut attribute = EnvironmentAttribute::empty();
        attribute.set(EnvironmentAttribute::LIGHTING, lit);
        attribute.set(EnvironmentAttribute::SEMI_TRANSPARENT, transparency);
        Ok(Effect { attribute, ambient, light })
    }
}
