use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::{javax::microedition::m3g::Object3D, net::wie::M3GDecoder};

// class javax.microedition.m3g.Loader
#[java_class(name = "javax/microedition/m3g/Loader", public)]
pub struct Loader;

#[java_methods]
impl Loader {
    #[method(public, static)]
    async fn load(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<ClassInstanceRef<Array<Object3D>>> {
        tracing::debug!("javax.microedition.m3g.Loader::load({name:?})");

        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "name").await);
        }
        jvm.invoke_static(
            "net/wie/M3GDecoder",
            "decodeResource",
            "(Ljava/lang/String;Lnet/wie/M3GDecoder;)[Ljavax/microedition/m3g/Object3D;",
            (name, ClassInstanceRef::<M3GDecoder>::new(None)),
        )
        .await
    }

    #[method(public, static, name = "load")]
    async fn load_bytes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        data: ClassInstanceRef<Array<i8>>,
        offset: i32,
    ) -> JvmResult<ClassInstanceRef<Array<Object3D>>> {
        tracing::debug!("javax.microedition.m3g.Loader::load({data:?}, {offset})");

        if data.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "data").await);
        }
        let len = jvm.array_length(&data).await?;
        if offset as usize >= len {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "offset").await);
        }
        jvm.invoke_static(
            "net/wie/M3GDecoder",
            "decodeBytes",
            "([BI)[Ljavax/microedition/m3g/Object3D;",
            (data, offset),
        )
        .await
    }
}
