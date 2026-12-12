use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, JavaError, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::{classes::javax::microedition::m3g::Object3D, format};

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
        let name = JavaLangString::to_rust_string(jvm, &name).await?;
        let result = format::resource(jvm, &name, &mut Vec::new()).await;
        Self::roots(jvm, result).await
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
        let bytes: Vec<i8> = jvm.load_array(&data, offset as usize, len - offset as usize).await?;
        let bytes: Vec<u8> = bytes.into_iter().map(|b| b as u8).collect();
        let result = format::decode(jvm, &bytes, &mut Vec::new()).await;
        Self::roots(jvm, result).await
    }

    async fn roots(jvm: &Jvm, result: Result<Vec<ClassInstanceRef<Object3D>>, format::Error>) -> JvmResult<ClassInstanceRef<Array<Object3D>>> {
        let objects = match result {
            Ok(objects) => objects,
            Err(format::Error::Java(JavaError::JavaException(e)))
                if jvm.is_instance(&*e, "java/lang/SecurityException") || jvm.is_instance(&*e, "java/lang/Error") =>
            {
                return Err(JavaError::JavaException(e));
            }
            Err(err) => {
                tracing::debug!("Invalid M3G or PNG resource: {err:?}");
                return Err(jvm.exception("java/io/IOException", "Cannot load M3G or PNG resource").await);
            }
        };
        let array = jvm.instantiate_array("Ljavax/microedition/m3g/Object3D;", objects.len()).await?;
        jvm.store_array(&array, 0, objects).await?;
        Ok(array.into())
    }
}
