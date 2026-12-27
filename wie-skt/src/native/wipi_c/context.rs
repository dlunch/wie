use alloc::{boxed::Box, format, vec, vec::Vec};
use core::mem::offset_of;

use bytemuck::{Pod, Zeroable};
use jvm::Jvm;
use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr};

use wie_backend::{Event, Instant, System};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, WieError, read_generic, write_generic};
use wie_wipi_c::{ArmWIPICContext, WIPICAllocation, WIPICCarrier, api::graphics::PixelOrder};

// The handset handle is the word immediately before the payload. MC_GETDPTR
// dereferences it, and native callers can also address the following bytes inline.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AllocationHeader {
    size: u32,
    ptr_data: u32,
}

pub type SktWIPICContext = ArmWIPICContext<SktWIPICCarrier>;

#[derive(Clone)]
pub struct SktWIPICCarrier;

#[async_trait::async_trait]
impl WIPICCarrier for SktWIPICCarrier {
    const PIXEL_OPERATION_ORDER: PixelOrder = PixelOrder::DestinationFirst;

    async fn screen_framebuffer(_core: &mut ArmCore, _jvm: &Jvm) -> Result<Option<WIPICFramebuffer>> {
        Ok(None)
    }

    fn alloc(core: &mut ArmCore, size: u32) -> Result<WIPICIndirectPtr> {
        let header = size_of::<AllocationHeader>() as u32;
        let total = size.checked_add(header).ok_or(WieError::AllocationFailure)?;
        let ptr = Allocator::alloc(core, total)?;
        write_generic(
            core,
            ptr,
            AllocationHeader {
                ptr_data: ptr + header,
                size: total,
            },
        )?;
        Ok(WIPICIndirectPtr(ptr + offset_of!(AllocationHeader, ptr_data) as u32))
    }

    fn live_allocation(core: &ArmCore, memory: WIPICIndirectPtr) -> Result<Option<WIPICAllocation>> {
        let Some(address) = memory.0.checked_sub(offset_of!(AllocationHeader, ptr_data) as u32) else {
            return Ok(None);
        };
        let AllocationHeader { size, ptr_data } = read_generic(core, address)?;
        if ptr_data != address + size_of::<AllocationHeader>() as u32 || !Allocator::is_allocated(core, address, size)? {
            return Ok(None);
        }

        Ok(Some(WIPICAllocation { address, size }))
    }

    fn data_ptr(core: &ArmCore, memory: WIPICIndirectPtr) -> Result<u32> {
        read_generic(core, memory.0)
    }

    async fn get_resource_size(system: &System, _jvm: &Jvm, name: &str) -> Result<Option<usize>> {
        system.filesystem().size(name).await
    }

    async fn read_resource(system: &System, _jvm: &Jvm, name: &str) -> Result<Vec<u8>> {
        let fs = system.filesystem();
        let size = fs
            .size(name)
            .await?
            .ok_or_else(|| WieError::FatalError(format!("Missing SKT resource {name}")))?;
        let mut data = vec![0; size];
        let count = fs.read(name, 0, size, &mut data).await?.unwrap_or_default();
        data.truncate(count);
        Ok(data)
    }

    fn queue_timer(system: &System, due: Instant, event: Event) {
        let task_system = system.clone();
        system.spawn(move || async move {
            let now = task_system.platform().now();
            if due > now {
                task_system.sleep(due - now).await;
            }
            task_system.event_queue().push(event);
            Ok(())
        });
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
            let mut context = SktWIPICContext::new(core, system, jvm);

            let memory = kernel::alloc(&mut context, 84).await.unwrap();
            kernel::free(&mut context, memory).await.unwrap();
            let reused = kernel::alloc(&mut context, 84).await.unwrap();
            assert_eq!(reused.0, memory.0);
            Ok(())
        })
    }
}
