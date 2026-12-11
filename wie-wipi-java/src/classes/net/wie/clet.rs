use alloc::{boxed::Box, sync::Arc, vec};
use jvm::{Jvm, Result as JvmResult, runtime::JavaLangString};
use wie_jvm_support::JvmImplementation;

use super::{clet_wrapper::CletWrapper, clet_wrapper_card::CletWrapperCard};

pub enum CletCall {
    Start,
    Paint,
    Key { kind: i32, key: i32 },
    Notify { kind: i32, param1: i32, param2: i32 },
}

#[async_trait::async_trait]
pub trait CletCallbacks: Send + Sync {
    async fn call(&self, jvm: &Jvm, address: u32, call: CletCall) -> JvmResult<()>;
}

pub type CletWrapperContext = Arc<dyn CletCallbacks>;

pub async fn register(jvm: &Jvm, implementation: &impl JvmImplementation, context: CletWrapperContext) -> JvmResult<()> {
    for proto in [CletWrapper::as_proto(), CletWrapperCard::as_proto()] {
        let class = implementation.define_class_rust(jvm, proto, context.clone()).await?;
        jvm.register_class(class, None).await?;
    }
    Ok(())
}

pub struct Clet {
    pub start_clet: u32,
    pub pause_clet: u32,
    pub resume_clet: u32,
    pub destroy_clet: u32,
    pub paint_clet: u32,
    pub handle_clet_event: u32,
}

impl Clet {
    pub async fn launch(&self, jvm: &Jvm) -> JvmResult<()> {
        for (name, address) in [
            ("startClet", self.start_clet),
            ("pauseClet", self.pause_clet),
            ("resumeClet", self.resume_clet),
            ("destroyClet", self.destroy_clet),
            ("paintClet", self.paint_clet),
            ("handleCletEvent", self.handle_clet_event),
        ] {
            jvm.put_static_field("net/wie/CletWrapper", name, "I", address as i32).await?;
        }
        let main_class = JavaLangString::from_rust_string(jvm, "net/wie/CletWrapper").await?;
        let args = jvm.instantiate_array("Ljava/lang/String;", 1).await?;
        jvm.store_array(&args, 0, vec![main_class]).await?;
        jvm.invoke_static("org/kwis/msp/lcdui/Main", "startClet", "([Ljava/lang/String;)V", (args,))
            .await
    }
}
