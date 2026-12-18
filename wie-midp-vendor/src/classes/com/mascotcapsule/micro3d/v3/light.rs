use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::{
    fixed::{Fixed, FixedVector},
    scene::Effect,
};

use crate::classes::com::mascotcapsule::micro3d::v3::Vector3D;

// class com.mascotcapsule.micro3d.v3.Light
#[java_class(name = "com/mascotcapsule/micro3d/v3/Light", public)]
pub struct Light {
    #[field(private)]
    direction: ClassInstanceRef<Vector3D>,
    #[field(private)]
    dirIntensity: i32,
    #[field(private)]
    ambIntensity: i32,
}

#[java_methods]
impl Light {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Light::<init>({this:?})");

        // Light(new Vector3D(0, 0, 4096), 4096, 0) (Light()).
        let dir = jvm
            .new_class("com/mascotcapsule/micro3d/v3/Vector3D", "(III)V", (0, 0, Fixed::ONE.0))
            .await?;
        jvm.invoke_special(
            &this,
            "com/mascotcapsule/micro3d/v3/Light",
            "<init>",
            "(Lcom/mascotcapsule/micro3d/v3/Vector3D;II)V",
            (dir, Fixed::ONE.0, 0),
        )
        .await
    }

    #[method(constructor, public)]
    async fn init_with_terms(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        dir: ClassInstanceRef<Vector3D>,
        dir_intensity: i32,
        amb_intensity: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Light::<init>({this:?}, {dir:?}, {dir_intensity}, {amb_intensity})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        if dir.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "dir").await);
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Light",
            "direction",
            "Lcom/mascotcapsule/micro3d/v3/Vector3D;",
            dir,
        )
        .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Light", "dirIntensity", "I", dir_intensity)
            .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Light", "ambIntensity", "I", amb_intensity)
            .await
    }

    #[method(public, final)]
    async fn set_parallel_light_direction(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        v: ClassInstanceRef<Vector3D>,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Light::setParallelLightDirection({this:?}, {v:?})");

        if v.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "v").await);
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Light",
            "direction",
            "Lcom/mascotcapsule/micro3d/v3/Vector3D;",
            v,
        )
        .await
    }

    #[method(public, final)]
    async fn set_direction(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, v: ClassInstanceRef<Vector3D>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Light::setDirection({this:?}, {v:?})");

        jvm.invoke_virtual(
            &this,
            "com/mascotcapsule/micro3d/v3/Light",
            "setParallelLightDirection",
            "(Lcom/mascotcapsule/micro3d/v3/Vector3D;)V",
            (v,),
        )
        .await
    }

    #[method(public, final)]
    async fn set_parallel_light_intensity(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, p: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Light::setParallelLightIntensity({this:?}, {p})");

        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Light", "dirIntensity", "I", p).await
    }

    #[method(public, final)]
    async fn set_dir_intensity(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, p: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Light::setDirIntensity({this:?}, {p})");

        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/Light", "setParallelLightIntensity", "(I)V", (p,))
            .await
    }

    #[method(public, final)]
    async fn set_ambient_intensity(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, p: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Light::setAmbientIntensity({this:?}, {p})");

        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Light", "ambIntensity", "I", p).await
    }

    #[method(public, final)]
    async fn set_amb_intensity(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, p: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Light::setAmbIntensity({this:?}, {p})");

        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/Light", "setAmbientIntensity", "(I)V", (p,))
            .await
    }

    /// The ambient intensity. Intensities are not clamped to a sum of 4096 (programming manual §4.6.1 states the
    /// limit as a usage rule); lit colours saturate at flush.
    pub async fn ambient(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Fixed> {
        let ambient: i32 = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Light", "ambIntensity", "I").await?;
        Ok(Fixed(ambient))
    }

    /// The effect's light vector.
    pub async fn vector(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<FixedVector> {
        let direction: ClassInstanceRef<Vector3D> = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/Light",
                "direction",
                "Lcom/mascotcapsule/micro3d/v3/Vector3D;",
            )
            .await?;
        let direction = Vector3D::vector(jvm, &direction).await?;
        let intensity: i32 = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Light", "dirIntensity", "I").await?;
        Ok(Effect::light_vector(direction, Fixed(intensity)))
    }
}
