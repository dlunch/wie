use bytemuck::Zeroable;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::{
    fixed::{Fixed, FixedVector},
    scene::{Effect, EnvironmentAttribute},
};

// class com.mascotcapsule.micro3d.v3.Effect3D
#[java_class(name = "com/mascotcapsule/micro3d/v3/Effect3D", public)]
pub struct Effect3D {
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

    pub async fn effect(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Effect> {
        let transparency: bool = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Effect3D", "transparency", "Z").await?;
        Ok(Effect {
            attribute: if transparency {
                EnvironmentAttribute::SEMI_TRANSPARENT
            } else {
                EnvironmentAttribute::empty()
            },
            // Without a light nothing is lit, so the light terms are unused.
            ambient: Fixed(0),
            light: FixedVector::zeroed(),
        })
    }
}
