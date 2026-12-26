use glam::IVec3;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class m.V3
#[java_class(name = "m/V3", public)]
pub struct V3 {
    #[field(public)]
    x: i32,
    #[field(public)]
    y: i32,
    #[field(public)]
    z: i32,
}

#[java_methods]
impl V3 {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("m.V3::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(constructor, public)]
    async fn init_with_vector(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, v: ClassInstanceRef<V3>) -> JvmResult<()> {
        tracing::debug!("m.V3::<init>({this:?}, {v:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let vector = Self::vector(jvm, &v).await?;
        Self::set_vector(jvm, &this, vector).await
    }

    #[method(constructor, public)]
    async fn init_with_components(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, z: i32) -> JvmResult<()> {
        tracing::debug!("m.V3::<init>({this:?}, {x}, {y}, {z})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        Self::set_vector(jvm, &this, IVec3::new(x, y, z)).await
    }

    #[method(public)]
    async fn dot(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, v: ClassInstanceRef<V3>) -> JvmResult<i32> {
        tracing::warn!("stub m.V3::dot({this:?}, {v:?})");

        Ok(0)
    }

    #[method(public)]
    async fn cross(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, a: ClassInstanceRef<V3>, b: ClassInstanceRef<V3>) -> JvmResult<()> {
        tracing::warn!("stub m.V3::cross({this:?}, {a:?}, {b:?})");

        Ok(())
    }

    pub async fn vector(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<IVec3> {
        if this.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "vector").await);
        }
        Ok(IVec3 {
            x: jvm.get_field(this, "m/V3", "x", "I").await?,
            y: jvm.get_field(this, "m/V3", "y", "I").await?,
            z: jvm.get_field(this, "m/V3", "z", "I").await?,
        })
    }

    pub async fn set_vector(jvm: &Jvm, this: &ClassInstanceRef<Self>, vector: IVec3) -> JvmResult<()> {
        if this.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "vector").await);
        }
        jvm.put_field(this, "m/V3", "x", "I", vector.x).await?;
        jvm.put_field(this, "m/V3", "y", "I", vector.y).await?;
        jvm.put_field(this, "m/V3", "z", "I", vector.z).await
    }
}
