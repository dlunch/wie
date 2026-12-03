use alloc::boxed::Box;
use core::{mem::size_of, pin::Pin, task::Poll};

use bytemuck::Zeroable;
use futures::future::poll_fn;
use wipi_types::ktf::mn::context::MnThreadContext;

use wie_backend::TaskRunner;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, write_generic};

use crate::{
    emulator::IMAGE_BASE,
    runtime::{KtfJvmSupport, KtfJvmThreadContext, image::ClientBinLayout, java::jvm_support::MN_NATIVE_STACK_SIZE},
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
                        let size = size_of::<KtfJvmThreadContext>() as u32;
                        let ptr = Allocator::alloc(&mut core, size)?;
                        write_generic(&mut core, ptr, KtfJvmThreadContext::zeroed())?;
                        (ptr, size, KtfJvmSupport::set_current_thread_context, None)
                    }
                    ClientBinLayout::Mn => {
                        let stack = core.allocate_alternate_stack(MN_NATIVE_STACK_SIZE)?;
                        let size = size_of::<MnThreadContext>() as u32;
                        let ptr = Allocator::alloc(&mut core, size)?;
                        write_generic(
                            &mut core,
                            ptr,
                            MnThreadContext {
                                native_sp: stack.top(),
                                class_base: IMAGE_BASE,
                                ..MnThreadContext::zeroed()
                            },
                        )?;
                        let mut registers = core.save_context();
                        registers.fp = ptr;
                        core.restore_context(&registers);
                        (ptr, size, KtfJvmSupport::set_current_mn_thread_context, Some(stack))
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
