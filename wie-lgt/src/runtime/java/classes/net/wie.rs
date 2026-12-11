mod lgt_class_loader;

use alloc::{boxed::Box, string::ToString};
use core::mem::offset_of;

use jvm::{Jvm, Result as JvmResult};

use wie_core_arm::ArmCore;
use wie_util::read_generic;
use wie_wipi_java::CletContext;
use wipi_types::lgt::CletFunctions;

use crate::runtime::{globals::CLET_FUNCTIONS, with_arm_context};

pub struct LgtCletContext {
    pub core: ArmCore,
}

impl LgtCletContext {
    async fn run_function(&self, jvm: &Jvm, offset: usize, args: &[u32]) -> JvmResult<()> {
        let result = async {
            let address: u32 = read_generic(&self.core, CLET_FUNCTIONS + offset as u32)?;
            self.core.clone().run_function(address, args).await
        }
        .await;
        match result {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = with_arm_context(&self.core, error).to_string();
                Err(jvm.exception("net/wie/WieError", &message).await)
            }
        }
    }
}

#[async_trait::async_trait]
impl CletContext for LgtCletContext {
    async fn start(&self, jvm: &Jvm) -> JvmResult<()> {
        self.run_function(jvm, offset_of!(CletFunctions, start_clet), &[]).await
    }

    async fn pause(&self, jvm: &Jvm) -> JvmResult<()> {
        self.run_function(jvm, offset_of!(CletFunctions, pause_clet), &[]).await
    }

    async fn resume(&self, jvm: &Jvm) -> JvmResult<()> {
        self.run_function(jvm, offset_of!(CletFunctions, resume_clet), &[]).await
    }

    async fn destroy(&self, jvm: &Jvm) -> JvmResult<()> {
        self.run_function(jvm, offset_of!(CletFunctions, destroy_clet), &[]).await
    }

    async fn paint(&self, jvm: &Jvm) -> JvmResult<()> {
        self.run_function(jvm, offset_of!(CletFunctions, paint_clet), &[]).await
    }

    async fn key_notify(&self, jvm: &Jvm, kind: i32, key: i32) -> JvmResult<()> {
        self.run_function(jvm, offset_of!(CletFunctions, handle_clet_event), &[(kind + 501) as u32, key as u32, 0])
            .await
    }

    async fn notify_event(&self, jvm: &Jvm, kind: i32, param1: i32, param2: i32) -> JvmResult<()> {
        self.run_function(
            jvm,
            offset_of!(CletFunctions, handle_clet_event),
            &[kind as u32, param1 as u32, param2 as u32],
        )
        .await
    }
}

pub use self::lgt_class_loader::LgtClassLoader;
