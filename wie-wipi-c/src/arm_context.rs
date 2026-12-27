use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use core::marker::PhantomData;

use jvm::{ClassInstance, Jvm, runtime::JavaLangString};
use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr, WIPICWord};

use wie_backend::{Event, Instant, System};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, ByteWrite, Result, WieError};

use crate::{WIPICContext, WIPICMethodBody, api::graphics::PixelOrder};

/// Heap block behind a handle, including the header its carrier puts before the payload.
pub struct WIPICAllocation {
    pub address: WIPICWord,
    pub size: WIPICWord,
}

/// What differs between the carriers' native WIPI C runtimes.
#[async_trait::async_trait]
pub trait WIPICCarrier: Clone + Send + Sync + 'static {
    const PIXEL_OPERATION_ORDER: PixelOrder;

    async fn screen_framebuffer(core: &mut ArmCore, jvm: &Jvm) -> Result<Option<WIPICFramebuffer>>;
    fn alloc(core: &mut ArmCore, size: WIPICWord) -> Result<WIPICIndirectPtr>;
    /// Finds the heap block of a handle `alloc` gave out, or `None` if the handle has no live block.
    fn live_allocation(core: &ArmCore, memory: WIPICIndirectPtr) -> Result<Option<WIPICAllocation>>;
    fn data_ptr(core: &ArmCore, memory: WIPICIndirectPtr) -> Result<WIPICWord>;
    async fn get_resource_size(system: &System, jvm: &Jvm, name: &str) -> Result<Option<usize>>;
    async fn read_resource(system: &System, jvm: &Jvm, name: &str) -> Result<Vec<u8>>;
    /// Queues the event of a timer that expires at `due`.
    fn queue_timer(system: &System, due: Instant, event: Event);
}

/// Context of WIPI C code that runs on the ARM core next to the JVM.
#[derive(Clone)]
pub struct ArmWIPICContext<C> {
    core: ArmCore,
    system: System,
    jvm: Jvm,
    carrier: PhantomData<C>,
}

impl<C> ArmWIPICContext<C> {
    pub fn new(core: ArmCore, system: System, jvm: Jvm) -> Self {
        Self {
            core,
            system,
            jvm,
            carrier: PhantomData,
        }
    }
}

#[async_trait::async_trait]
impl<C: WIPICCarrier> WIPICContext for ArmWIPICContext<C> {
    async fn screen_framebuffer(&mut self) -> Result<Option<WIPICFramebuffer>> {
        C::screen_framebuffer(&mut self.core, &self.jvm).await
    }

    fn alloc_raw(&mut self, size: WIPICWord) -> Result<WIPICWord> {
        Allocator::alloc(&mut self.core, size)
    }

    fn alloc(&mut self, size: WIPICWord) -> Result<WIPICIndirectPtr> {
        C::alloc(&mut self.core, size)
    }

    fn free(&mut self, memory: WIPICIndirectPtr) -> Result<()> {
        let allocation = match C::live_allocation(&self.core, memory) {
            // The header of an arbitrary pointer may be unmapped.
            Err(WieError::InvalidMemoryAccess(_)) => None,
            allocation => allocation?,
        };
        let Some(allocation) = allocation else {
            tracing::warn!("Ignoring free of {:#x}, which is not a live allocation", memory.0);
            return Ok(());
        };

        self.free_raw(allocation.address, allocation.size)
    }

    fn free_raw(&mut self, address: WIPICWord, size: WIPICWord) -> Result<()> {
        Allocator::free(&mut self.core, address, size)
    }

    fn data_ptr(&self, memory: WIPICIndirectPtr) -> Result<WIPICWord> {
        C::data_ptr(&self.core, memory)
    }

    async fn call_function(&mut self, address: WIPICWord, args: &[WIPICWord]) -> Result<WIPICWord> {
        self.core.run_function(address, args).await
    }

    fn system(&self) -> &System {
        &self.system
    }

    fn spawn(&mut self, callback: WIPICMethodBody) -> Result<()> {
        let mut context = self.clone();
        self.system.spawn(async move || {
            context.jvm.attach_thread(None).await.unwrap();
            callback.call(&mut context, &[]).await?;
            context.jvm.detach_thread().unwrap();

            Ok(())
        });

        Ok(())
    }

    async fn java_property(&self, name: &str) -> Result<Option<String>> {
        let name = JavaLangString::from_rust_string(&self.jvm, name).await.unwrap();
        let value: Option<Arc<dyn ClassInstance>> = self
            .jvm
            .invoke_static("java/lang/System", "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", (name,))
            .await
            .unwrap();

        Ok(match value {
            Some(value) => Some(JavaLangString::to_rust_string(&self.jvm, &value).await.unwrap()),
            None => None,
        })
    }

    async fn get_resource_size(&self, name: &str) -> Result<Option<usize>> {
        C::get_resource_size(&self.system, &self.jvm, name).await
    }

    async fn read_resource(&self, name: &str) -> Result<Vec<u8>> {
        C::read_resource(&self.system, &self.jvm, name).await
    }

    fn set_timer(&mut self, due: Instant, callback: WIPICMethodBody) {
        let mut context = self.clone();
        let event = Event::timer(due, move || async move {
            callback.call(&mut context, &[]).await?;
            Ok(())
        });

        C::queue_timer(&self.system, due, event)
    }

    fn pixel_operation_order(&self) -> PixelOrder {
        C::PIXEL_OPERATION_ORDER
    }
}

impl<C: Send + Sync> ByteRead for ArmWIPICContext<C> {
    fn read_bytes(&self, address: WIPICWord, result: &mut [u8]) -> Result<usize> {
        self.core.read_bytes(address, result)
    }
}

impl<C: Send + Sync> ByteWrite for ArmWIPICContext<C> {
    fn write_bytes(&mut self, address: WIPICWord, data: &[u8]) -> Result<()> {
        self.core.write_bytes(address, data)
    }
}
