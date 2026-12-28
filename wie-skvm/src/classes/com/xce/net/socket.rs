use jvm::{Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.xce.net.Socket
#[java_class(name = "com/xce/net/Socket", public)]
pub struct Socket;

#[java_methods]
impl Socket {
    #[method(name = "PPPClose", public, static)]
    async fn ppp_close(_jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::warn!("stub com.xce.net.Socket::PPPClose()");

        Ok(())
    }

    #[method(name = "setPPPPreserveTime", public, static)]
    async fn set_ppp_preserve_time(_jvm: &Jvm, _context: &mut WieJvmContext, time: i32) -> JvmResult<()> {
        tracing::warn!("stub com.xce.net.Socket::setPPPPreserveTime({time})");

        Ok(())
    }
}
