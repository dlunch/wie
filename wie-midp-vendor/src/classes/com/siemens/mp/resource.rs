use jvm::{JavaChar, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.siemens.mp.resource.Resource
#[java_class(name = "com/siemens/mp/resource/Resource", public)]
pub struct Resource;

#[java_methods]
impl Resource {
    #[method(public, static)]
    async fn get_center_key_icon(_: &Jvm, _: &mut WieJvmContext, key: i32) -> JvmResult<JavaChar> {
        tracing::warn!("stub com.siemens.mp.resource.Resource::getCenterKeyIcon({key})");

        Ok(0)
    }
}
