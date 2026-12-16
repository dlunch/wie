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
    async fn init(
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

    /// The ambient intensity and the effect's light vector. Intensities are not clamped to a sum of 4096
    /// (programming manual §4.6.1 states the limit as a usage rule); lit colours saturate at flush.
    pub async fn terms(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<(Fixed, FixedVector)> {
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
        let ambient: i32 = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Light", "ambIntensity", "I").await?;
        Ok((Fixed(ambient), Effect::light_vector(direction, Fixed(intensity))))
    }
}
