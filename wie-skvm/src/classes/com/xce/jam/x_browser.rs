use jvm::{Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.xce.jam.XBrowser
#[java_class(name = "com/xce/jam/XBrowser", public)]
pub struct XBrowser;

#[java_methods]
impl XBrowser {
    #[method(public, static)]
    async fn set_network_mode(_jvm: &Jvm, _context: &mut WieJvmContext, mode: i32) -> JvmResult<()> {
        tracing::warn!("stub com.xce.jam.XBrowser::setNetworkMode({mode})");

        Ok(())
    }
}
