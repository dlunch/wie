use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_backend::render::texture::Texture as RenderTexture;
use wie_jvm_support::WieJvmContext;
use wie_micro3d::texture;

// class com.mascotcapsule.micro3d.v3.Texture
#[java_class(name = "com/mascotcapsule/micro3d/v3/Texture", public)]
pub struct Texture {
    // The BMP file; null after dispose.
    #[field(private)]
    bmp: ClassInstanceRef<Array<i8>>,
    // False for an environment map.
    #[field(private)]
    isForModel: bool,
}

#[java_methods]
impl Texture {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        b: ClassInstanceRef<Array<i8>>,
        is_for_model: bool,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Texture::<init>({this:?}, {b:?}, {is_for_model})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let Some(bytes) = super::bytes(jvm, &b).await? else {
            return Err(jvm.exception("java/lang/NullPointerException", "b").await);
        };
        if texture::decode(&bytes).is_none() {
            return Err(jvm.exception("java/lang/RuntimeException", "texture data").await);
        }
        // A copy: later changes to the caller's array do not reach the loaded data.
        let bmp = super::byte_array(jvm, &bytes).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Texture", "bmp", "[B", bmp).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Texture", "isForModel", "Z", is_for_model)
            .await
    }

    #[method(constructor, public)]
    async fn init_with_resource(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        name: ClassInstanceRef<String>,
        is_for_model: bool,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Texture::<init>({this:?}, {name:?}, {is_for_model})");

        let bytes = super::resource(jvm, &name).await?;
        let b = super::byte_array(jvm, &bytes).await?;
        jvm.invoke_special(&this, "com/mascotcapsule/micro3d/v3/Texture", "<init>", "([BZ)V", (b, is_for_model))
            .await
    }

    #[method(public, final)]
    async fn dispose(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Texture::dispose({this:?})");

        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Texture",
            "bmp",
            "[B",
            ClassInstanceRef::<Array<i8>>::new(None),
        )
        .await
    }

    pub async fn is_for_model(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<bool> {
        jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Texture", "isForModel", "Z").await
    }

    /// The decoded image, or None after dispose.
    pub async fn texture(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Option<RenderTexture>> {
        let bmp = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Texture", "bmp", "[B").await?;
        Ok(super::bytes(jvm, &bmp).await?.and_then(|bmp| texture::decode(&bmp)))
    }
}
