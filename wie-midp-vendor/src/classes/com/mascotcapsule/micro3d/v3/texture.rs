use alloc::vec::Vec;

use bytemuck::cast_slice;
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
        name: ClassInstanceRef<String>,
        is_for_model: bool,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Texture::<init>({this:?}, {name:?}, {is_for_model})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let bytes = super::resource(jvm, &name).await?;
        if texture::decode(&bytes).is_none() {
            return Err(jvm.exception("java/lang/RuntimeException", "texture data").await);
        }
        let bmp = jvm.instantiate_array("B", bytes.len()).await?;
        jvm.store_array(&bmp, 0, cast_slice::<u8, i8>(&bytes).iter().copied()).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Texture", "bmp", "[B", bmp).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Texture", "isForModel", "Z", is_for_model)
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

    /// The decoded image, or None after dispose.
    pub async fn texture(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Option<RenderTexture>> {
        let bmp: ClassInstanceRef<Array<i8>> = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Texture", "bmp", "[B").await?;
        if bmp.is_null() {
            return Ok(None);
        }
        let bytes: Vec<i8> = jvm.load_array(&bmp, 0, jvm.array_length(&bmp).await?).await?;
        Ok(texture::decode(cast_slice(&bytes)))
    }
}
