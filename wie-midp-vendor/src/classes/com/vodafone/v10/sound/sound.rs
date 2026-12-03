use alloc::vec::Vec;

use jvm::{
    Array, ClassInstanceRef, Jvm, Result as JvmResult,
    runtime::{JavaIoInputStream, JavaLangString},
};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::{JvmSupport, WieJvmContext};

// class com.vodafone.v10.sound.Sound
#[java_class(name = "com/vodafone/v10/sound/Sound", public)]
pub struct Sound {
    #[field(private)]
    data: ClassInstanceRef<Array<i8>>,
}

#[java_methods]
impl Sound {
    // The url names a resource of the application's JAR.
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, url: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.vodafone.v10.sound.Sound::<init>({this:?}, {url:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        let url = JavaLangString::to_rust_string(jvm, &url).await?;
        let Some(stream) = JvmSupport::open_resource(jvm, &url).await? else {
            return Err(jvm.exception("java/io/IOException", "Resource not found").await);
        };
        let bytes = JavaIoInputStream::read_until_end(jvm, &stream).await?;

        let mut data = jvm.instantiate_array("B", bytes.len()).await?;
        jvm.store_array(&mut data, 0, bytes.into_iter().map(|byte| byte as i8).collect::<Vec<_>>())
            .await?;
        jvm.put_field(&mut this, "com/vodafone/v10/sound/Sound", "data", "[B", data).await
    }
}
