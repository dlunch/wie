use bytemuck::cast;
use glam::IVec3;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::fixed::FixedVector;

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
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Vector3D::<init>({this:?})");

        // All components start at 0 (Vector3D()).
        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(constructor, public)]
    async fn init_with_components(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, z: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Vector3D::<init>({this:?}, {x}, {y}, {z})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        Self::set_vector(jvm, &this, IVec3::new(x, y, z)).await
    }

    #[method(public, final)]
    async fn set(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, z: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Vector3D::set({this:?}, {x}, {y}, {z})");

        Self::set_vector(jvm, &this, IVec3::new(x, y, z)).await
    }

    #[method(public, final, name = "set")]
    async fn set_from(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, v: ClassInstanceRef<Vector3D>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Vector3D::set({this:?}, {v:?})");

        let vector = Self::vector(jvm, &v).await?;
        Self::set_vector(jvm, &this, vector).await
    }

    #[method(public, final)]
    async fn unit(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Vector3D::unit({this:?})");

        let vector = Self::vector(jvm, &this).await?;
        // Nothing happens to the zero vector (Vector3D.unit).
        if vector == IVec3::ZERO {
            return Ok(());
        }
        Self::set_vector(jvm, &this, cast(FixedVector::unit(vector))).await
    }

    #[method(public, static, final)]
    async fn inner_product(jvm: &Jvm, _: &mut WieJvmContext, v1: ClassInstanceRef<Vector3D>, v2: ClassInstanceRef<Vector3D>) -> JvmResult<i32> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Vector3D::innerProduct({v1:?}, {v2:?})");

        Ok(Self::vector(jvm, &v1).await?.dot(Self::vector(jvm, &v2).await?))
    }

    #[method(public, final)]
    async fn outer_product(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, v: ClassInstanceRef<Vector3D>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Vector3D::outerProduct({this:?}, {v:?})");

        let product = Self::vector(jvm, &this).await?.cross(Self::vector(jvm, &v).await?);
        Self::set_vector(jvm, &this, product).await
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

    async fn set_vector(jvm: &Jvm, this: &ClassInstanceRef<Self>, vector: IVec3) -> JvmResult<()> {
        jvm.put_field(this, "com/mascotcapsule/micro3d/v3/Vector3D", "x", "I", vector.x).await?;
        jvm.put_field(this, "com/mascotcapsule/micro3d/v3/Vector3D", "y", "I", vector.y).await?;
        jvm.put_field(this, "com/mascotcapsule/micro3d/v3/Vector3D", "z", "I", vector.z).await
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
    use test_utils::run_jvm_test;

    use super::Vector3D;

    async fn vector(jvm: &Jvm, x: i32, y: i32, z: i32) -> JvmResult<ClassInstanceRef<Vector3D>> {
        Ok(jvm.new_class("com/mascotcapsule/micro3d/v3/Vector3D", "(III)V", (x, y, z)).await?.into())
    }

    #[test]
    fn unit_keeps_the_zero_vector_and_outer_product_takes_this_first() {
        run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            let zero = vector(&jvm, 0, 0, 0).await?;
            let _: () = jvm
                .invoke_virtual(&zero, "com/mascotcapsule/micro3d/v3/Vector3D", "unit", "()V", ())
                .await?;
            assert_eq!(Vector3D::vector(&jvm, &zero).await?.to_array(), [0, 0, 0]);

            let x = vector(&jvm, 2, 0, 0).await?;
            let y = vector(&jvm, 0, 3, 0).await?;
            let _: () = jvm
                .invoke_virtual(
                    &x,
                    "com/mascotcapsule/micro3d/v3/Vector3D",
                    "outerProduct",
                    "(Lcom/mascotcapsule/micro3d/v3/Vector3D;)V",
                    (y,),
                )
                .await?;
            assert_eq!(Vector3D::vector(&jvm, &x).await?.to_array(), [0, 0, 6]);
            Ok(())
        })
        .unwrap();
    }
}
