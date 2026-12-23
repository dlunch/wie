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

    fn shutdown(&self) {
        self.core.unregister_svc_handlers();
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc};
    use core::{
        mem::size_of,
        sync::atomic::{AtomicU32, AtomicUsize, Ordering},
    };

    use test_utils::TestPlatform;
    use wie_backend::{RunningApp, System, YieldFuture};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, WieError, read_generic};

    use crate::runtime::{
        image::{ClientBinLayout, IMAGE_BASE},
        java::{
            mn::thread_context::{current_mn_thread_context, set_mn_thread_context_slot},
            self_relocating::thread_context::current_thread_context,
        },
    };

    use super::KtfTaskRunner;

    #[test]
    fn switches_jvm_thread_context_between_tasks() -> Result<()> {
        for layout in [ClientBinLayout::SelfRelocating, ClientBinLayout::Mn] {
            let mn = matches!(layout, ClientBinLayout::Mn);
            let mut core = ArmCore::new(wie_backend::Options::default())?;
            Allocator::init(&mut core)?;

            if mn {
                core.map(IMAGE_BASE, size_of::<u32>() as u32)?;
                set_mn_thread_context_slot(&mut core, IMAGE_BASE)?;
            }
            let current_context = if mn { current_mn_thread_context } else { current_thread_context };
            let system = RunningApp::new(System::new(
                Box::new(TestPlatform::new()),
                "",
                "",
                KtfTaskRunner { core: core.clone(), layout },
            ));
            let contexts = Arc::new([AtomicU32::new(0), AtomicU32::new(0)]);
            let completed = Arc::new(AtomicUsize::new(0));

            for index in 0..2 {
                let core = core.clone();
                let contexts = contexts.clone();
                let completed = completed.clone();
                system.spawn(async move || {
                    let before = current_context(&core)?;
                    YieldFuture::new().await;
                    let after = current_context(&core)?;
                    if before != after {
                        return Err(WieError::FatalError("KTF JVM thread context changed while the task was suspended".into()));
                    }

                    if mn {
                        assert_eq!(core.save_context().fp, after);
                        assert_eq!(read_generic::<u32, _>(&core, IMAGE_BASE)?, after);
                    }
                    contexts[index].store(before, Ordering::Relaxed);
                    completed.fetch_add(1, Ordering::Relaxed);

                    Ok(())
                });
            }

            while completed.load(Ordering::Relaxed) != 2 {
                system.tick()?;
            }

            let first = contexts[0].load(Ordering::Relaxed);
            let second = contexts[1].load(Ordering::Relaxed);
            assert_ne!(first, 0);
            assert_ne!(second, 0);
            assert_ne!(first, second);
        }

        Ok(())
    }
}
