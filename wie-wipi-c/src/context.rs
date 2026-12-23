use alloc::{boxed::Box, string::String, vec, vec::Vec};

use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr, WIPICWord};

use wie_backend::{Instant, System};
use wie_util::{ByteRead, ByteWrite, Result, WieError};

use crate::{
    WIPICMethodBody,
    api::graphics::PixelOrder,
    method::{ParamConverter, ResultConverter},
};

/// Heap block behind a handle, including the header its platform puts before the payload.
pub struct WIPICAllocation {
    pub address: WIPICWord,
    pub size: WIPICWord,
}

#[async_trait::async_trait]
pub trait WIPICContext: ByteRead + ByteWrite + Send + Sync {
    async fn screen_framebuffer(&mut self) -> Result<Option<WIPICFramebuffer>>;
    fn alloc_raw(&mut self, size: WIPICWord) -> Result<WIPICWord>;
    fn alloc(&mut self, size: WIPICWord) -> Result<WIPICIndirectPtr>;
    /// Platform half of `live_allocation`, which fails if the header of the handle is unmapped.
    fn read_allocation(&self, memory: WIPICIndirectPtr) -> Result<Option<WIPICAllocation>>;
    /// Finds the heap block of a handle `alloc` gave out, or `None` for any other pointer.
    fn live_allocation(&self, memory: WIPICIndirectPtr) -> Result<Option<WIPICAllocation>> {
        match self.read_allocation(memory) {
            // The header of an arbitrary pointer may be unmapped.
            Err(WieError::InvalidMemoryAccess(_)) => Ok(None),
            allocation => allocation,
        }
    }
    /// Frees a handle `alloc` gave out and ignores anything else. Apps free handles twice, and by then
    /// the block may be free or belong to another allocation.
    fn free(&mut self, memory: WIPICIndirectPtr) -> Result<()> {
        let Some(allocation) = self.live_allocation(memory)? else {
            tracing::warn!("Ignoring free of {:#x}, which is not a live allocation", memory.0);
            return Ok(());
        };

        self.free_raw(allocation.address, allocation.size)
    }
    fn free_raw(&mut self, address: WIPICWord, size: WIPICWord) -> Result<()>;
    fn data_ptr(&self, memory: WIPICIndirectPtr) -> Result<WIPICWord>;
    async fn call_function(&mut self, address: WIPICWord, args: &[WIPICWord]) -> Result<WIPICWord>;
    fn system(&self) -> &System;
    fn spawn(&mut self, callback: WIPICMethodBody) -> Result<()>;
    async fn java_property(&self, name: &str) -> Result<Option<String>>;
    async fn get_resource_size(&self, name: &str) -> Result<Option<usize>>;
    async fn read_resource(&self, name: &str) -> Result<Vec<u8>>;
    fn set_timer(&mut self, due: Instant, callback: WIPICMethodBody);
    /// Operand order of guest pixel operations, which differs between platform ABIs.
    fn pixel_operation_order(&self) -> PixelOrder;
}

pub struct WIPICResult {
    pub results: Vec<WIPICWord>,
}

impl ParamConverter<WIPICWord> for WIPICWord {
    fn convert(_: &mut dyn WIPICContext, raw: WIPICWord) -> WIPICWord {
        raw
    }
}

impl ParamConverter<WIPICIndirectPtr> for WIPICIndirectPtr {
    fn convert(_: &mut dyn WIPICContext, raw: WIPICWord) -> WIPICIndirectPtr {
        WIPICIndirectPtr(raw)
    }
}

impl ParamConverter<i32> for i32 {
    fn convert(_: &mut dyn WIPICContext, raw: WIPICWord) -> i32 {
        raw as _
    }
}

impl ResultConverter<u64> for u64 {
    fn convert(_: &mut dyn WIPICContext, result: u64) -> WIPICResult {
        WIPICResult {
            results: vec![result as u32, (result >> 32) as u32],
        }
    }
}

impl ResultConverter<WIPICWord> for WIPICWord {
    fn convert(_: &mut dyn WIPICContext, result: WIPICWord) -> WIPICResult {
        WIPICResult { results: vec![result] }
    }
}

impl ResultConverter<WIPICIndirectPtr> for WIPICIndirectPtr {
    fn convert(_: &mut dyn WIPICContext, result: WIPICIndirectPtr) -> WIPICResult {
        WIPICResult { results: vec![result.0] }
    }
}

impl ResultConverter<i32> for i32 {
    fn convert(_: &mut dyn WIPICContext, result: i32) -> WIPICResult {
        WIPICResult { results: vec![result as _] }
    }
}

impl ResultConverter<()> for () {
    fn convert(_: &mut dyn WIPICContext, _: ()) -> WIPICResult {
        WIPICResult { results: Vec::new() }
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::ResultConverter;

    use crate::test_context::TestContext;

    #[test]
    fn convert_u64_splits_low_and_high_words() {
        let mut context = TestContext::new();

        let result = <u64 as ResultConverter<u64>>::convert(&mut context, 0x1122_3344_5566_7788);

        assert_eq!(result.results, vec![0x5566_7788, 0x1122_3344]);
    }
}
