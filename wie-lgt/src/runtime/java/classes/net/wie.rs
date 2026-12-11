mod lgt_class_loader;

use alloc::{boxed::Box, string::ToString};

use jvm::{Jvm, Result as JvmResult};

use wie_core_arm::ArmCore;
use wie_wipi_java::classes::net::wie::clet::{CletCall, CletCallbacks};

use crate::runtime::with_arm_context;

pub struct LgtCletContext {
    pub core: ArmCore,
}

#[async_trait::async_trait]
impl CletCallbacks for LgtCletContext {
    async fn call(&self, jvm: &Jvm, address: u32, call: CletCall) -> JvmResult<()> {
        let args: &[u32] = match call {
            CletCall::Start | CletCall::Paint => &[],
            CletCall::Key { kind, key } => &[(kind + 501) as u32, key as u32, 0],
            CletCall::Notify { kind, param1, param2 } => &[kind as u32, param1 as u32, param2 as u32],
        };
        match self.core.clone().run_function(address, args).await {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = with_arm_context(&self.core, error).to_string();
                Err(jvm.exception("net/wie/WieError", &message).await)
            }
        }
    }
}

pub use self::lgt_class_loader::LgtClassLoader;
