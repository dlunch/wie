use alloc::boxed::Box;
use core::{pin::Pin, task::Poll};

use futures::future::poll_fn;

use wie_backend::TaskRunner;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::Result;

use super::{
    image::ClientBinLayout,
    java::{mn, self_relocating},
};

pub struct KtfTaskRunner {
    pub core: ArmCore,
    pub layout: ClientBinLayout,
}

#[async_trait::async_trait]
impl TaskRunner for KtfTaskRunner {
    async fn run(&self, mut future: Pin<Box<dyn Future<Output = Result<()>> + Send>>) -> Result<()> {
        let mut core = self.core.clone();
        let layout = self.layout;
        self.core
            .run_in_thread(move || async move {
                type SetCurrentContext = fn(&mut ArmCore, u32) -> Result<()>;
                let (ptr_context, size, set_current_context, _native_stack): (_, _, SetCurrentContext, _) = match layout {
                    ClientBinLayout::SelfRelocating => {
                        let (ptr, size) = self_relocating::thread_context::allocate_thread_context(&mut core)?;
                        (ptr, size, self_relocating::thread_context::set_current_thread_context, None)
                    }
                    ClientBinLayout::Mn => {
                        let (ptr, size, stack) = mn::thread_context::allocate_thread_context(&mut core)?;
                        (ptr, size, mn::thread_context::set_current_mn_thread_context, Some(stack))
                    }
                };
                let result = poll_fn(|context| {
                    if let Err(error) = set_current_context(&mut core, ptr_context) {
                        return Poll::Ready(Err(error));
                    }
                    future.as_mut().poll(context)
                })
                .await;
                Allocator::free(&mut core, ptr_context, size)?;
                result
            })?
            .await
    }
}
