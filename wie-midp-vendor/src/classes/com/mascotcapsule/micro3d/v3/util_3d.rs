use jvm::{Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::fixed::Angle;

// class com.mascotcapsule.micro3d.v3.Util3D
// sin and cos return 4096 = 1.0, the scale apps compute with; the javadoc's "multiplied by 1024" contradicts them.
#[java_class(name = "com/mascotcapsule/micro3d/v3/Util3D", public)]
pub struct Util3D;

#[java_methods]
impl Util3D {
    #[method(public, static, final)]
    async fn sqrt(_: &Jvm, _: &mut WieJvmContext, p: i32) -> JvmResult<i32> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Util3D::sqrt({p})");

        // The sign is ignored (Util3D.sqrt).
        Ok(p.unsigned_abs().isqrt() as i32)
    }

    #[method(public, static, final)]
    async fn sin(_: &Jvm, _: &mut WieJvmContext, p: i32) -> JvmResult<i32> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Util3D::sin({p})");

        Ok(Angle(p).sin().0)
    }

    #[method(public, static, final)]
    async fn cos(_: &Jvm, _: &mut WieJvmContext, p: i32) -> JvmResult<i32> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Util3D::cos({p})");

        Ok(Angle(p).cos().0)
    }
}
