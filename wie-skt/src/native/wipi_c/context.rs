use alloc::{boxed::Box, format, string::String, sync::Arc, vec, vec::Vec};
use core::mem::offset_of;

use bytemuck::{Pod, Zeroable};
use jvm::{ClassInstance, Jvm, runtime::JavaLangString};
use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr};

use wie_backend::{Event, Instant, System};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, ByteWrite, Result, WieError, read_generic, write_generic};
use wie_wipi_c::{WIPICAllocation, WIPICContext, WIPICMethodBody, api::graphics::PixelOrder};

// The handset handle is the word immediately before the payload. MC_GETDPTR
// dereferences it, and native callers can also address the following bytes inline.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AllocationHeader {
    size: u32,
    ptr_data: u32,
}

#[derive(Clone)]
pub struct SktWIPICContext {
    pub core: ArmCore,
    pub system: System,
    pub jvm: Jvm,
}

#[async_trait::async_trait]
impl WIPICContext for SktWIPICContext {
    async fn screen_framebuffer(&mut self) -> Result<Option<WIPICFramebuffer>> {
        Ok(None)
    }

    fn alloc_raw(&mut self, size: u32) -> Result<u32> {
        Allocator::alloc(&mut self.core, size)
    }

    fn alloc(&mut self, size: u32) -> Result<WIPICIndirectPtr> {
        let header = size_of::<AllocationHeader>() as u32;
        let total = size.checked_add(header).ok_or(WieError::AllocationFailure)?;
        let ptr = Allocator::alloc(&mut self.core, total)?;
        write_generic(
            &mut self.core,
            ptr,
            AllocationHeader {
                ptr_data: ptr + header,
                size: total,
            },
        )?;
        Ok(WIPICIndirectPtr(ptr + offset_of!(AllocationHeader, ptr_data) as u32))
    }

    fn live_allocation(&self, memory: WIPICIndirectPtr) -> Result<Option<WIPICAllocation>> {
        let Some(address) = memory.0.checked_sub(offset_of!(AllocationHeader, ptr_data) as u32) else {
            return Ok(None);
        };
        let AllocationHeader { size, ptr_data } = read_generic(&self.core, address)?;
        if ptr_data != address + size_of::<AllocationHeader>() as u32 || !Allocator::is_allocated(&self.core, address, size)? {
            return Ok(None);
        }

        Ok(Some(WIPICAllocation { address, size }))
    }

    fn free_raw(&mut self, address: u32, size: u32) -> Result<()> {
        Allocator::free(&mut self.core, address, size)
    }

    fn data_ptr(&self, memory: WIPICIndirectPtr) -> Result<u32> {
        read_generic(&self.core, memory.0)
    }

    async fn call_function(&mut self, address: u32, args: &[u32]) -> Result<u32> {
        self.core.run_function(address, args).await
    }

    fn system(&self) -> &System {
        &self.system
    }

    fn spawn(&mut self, callback: WIPICMethodBody) -> Result<()> {
        let mut context = self.clone();
        self.system.spawn(move || async move {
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
        self.system.filesystem().size(name).await
    }

    async fn read_resource(&self, name: &str) -> Result<Vec<u8>> {
        let fs = self.system.filesystem();
        let size = fs
            .size(name)
            .await?
            .ok_or_else(|| WieError::FatalError(format!("Missing SKT resource {name}")))?;
        let mut data = vec![0; size];
        let count = fs.read(name, 0, size, &mut data).await?.unwrap_or_default();
        data.truncate(count);
        Ok(data)
    }

    fn set_timer(&mut self, due: Instant, callback: WIPICMethodBody) {
        let context = self.clone();
        let system = self.system.clone();
        self.system.spawn(move || async move {
            let now = system.platform().now();
            if due > now {
                system.sleep(due - now).await;
            }
            system.event_queue().push(Event::timer(due, move || {
                let mut context = context.clone();
                async move {
                    callback.call(&mut context, &[]).await?;
                    Ok(())
                }
            }));
            Ok(())
        });
    }

    fn pixel_operation_order(&self) -> PixelOrder {
        PixelOrder::DestinationFirst
    }
}

impl ByteRead for SktWIPICContext {
    fn read_bytes(&self, address: u32, result: &mut [u8]) -> Result<usize> {
        self.core.read_bytes(address, result)
    }
}

impl ByteWrite for SktWIPICContext {
    fn write_bytes(&mut self, address: u32, data: &[u8]) -> Result<()> {
        self.core.write_bytes(address, data)
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::Options;
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::Result;
    use wie_wipi_c::api::kernel;

    use super::SktWIPICContext;

    #[test]
    fn free_releases_the_block_of_a_handle() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut context = SktWIPICContext { core, system, jvm };

            let memory = kernel::alloc(&mut context, 84).await.unwrap();
            kernel::free(&mut context, memory).await.unwrap();
            let reused = kernel::alloc(&mut context, 84).await.unwrap();
            assert_eq!(reused.0, memory.0);
            Ok(())
        })
    }
}
