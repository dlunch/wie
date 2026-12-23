use alloc::{boxed::Box, collections::BTreeMap, sync::Arc};

use spin::Mutex;

use wie_core_arm::{ArmCore, DoNothing, RegisteredFunction, SvcId};
use wie_util::{Result, WieError};

use crate::runtime::SVC_CATEGORY_JAVA;

pub mod interface;
pub mod jvm_support;
pub mod mn;
pub mod self_relocating;

pub type JavaSvcFunctionTable = Mutex<BTreeMap<u32, Arc<Box<dyn RegisteredFunction>>>>;
pub type JavaSvcFunctions = Arc<JavaSvcFunctionTable>;

async fn handle_java_svc(core: &mut ArmCore, svc_functions: &mut JavaSvcFunctions, id: SvcId) -> Result<DoNothing> {
    let function = {
        let svc_functions = svc_functions.lock();
        svc_functions
            .get(&id.0)
            .cloned()
            .ok_or_else(|| WieError::FatalError(alloc::format!("Unknown KTF Java SVC id {:#x}", id.0)))?
    };

    function.call(core).await?;
    Ok(DoNothing)
}

pub fn register_java_svc_handler(core: &mut ArmCore, svc_functions: &JavaSvcFunctions) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_JAVA, handle_java_svc, svc_functions)
}
