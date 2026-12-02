use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class wec.DMInfo
#[java_class(name = "wec/DMInfo", public, super)]
pub struct DMInfo;

#[java_methods]
impl DMInfo {
    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("wec.DMInfo::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(name = "getDMInfo", public, static)]
    async fn get_dm_info(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Self>> {
        tracing::debug!("wec.DMInfo::getDMInfo()");

        Ok(jvm.new_class("wec/DMInfo", "()V", ()).await?.into())
    }

    #[method(name = "gethandsetMIN", public)]
    async fn get_handset_min(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("wec.DMInfo::gethandsetMIN({this:?})");

        let key = JavaLangString::from_rust_string(jvm, "wie.phoneNumber").await?;
        jvm.invoke_static("java/lang/System", "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", (key,))
            .await
    }
}
