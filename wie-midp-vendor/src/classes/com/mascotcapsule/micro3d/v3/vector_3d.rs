use glam::IVec3;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.mascotcapsule.micro3d.v3.Vector3D
#[java_class(name = "com/mascotcapsule/micro3d/v3/Vector3D", public)]
pub struct Vector3D {
    #[field(public)]
    x: i32,
    #[field(public)]
    y: i32,
    #[field(public)]
    z: i32,
}

#[java_methods]
impl Vector3D {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, z: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Vector3D::<init>({this:?}, {x}, {y}, {z})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Vector3D", "x", "I", x).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Vector3D", "y", "I", y).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Vector3D", "z", "I", z).await
    }

    pub async fn vector(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<IVec3> {
        if this.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "vector").await);
        }
        Ok(IVec3 {
            x: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Vector3D", "x", "I").await?,
            y: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Vector3D", "y", "I").await?,
            z: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Vector3D", "z", "I").await?,
        })
    }
}
