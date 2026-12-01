use alloc::{boxed::Box, string::String, vec, vec::Vec};

use wipi_types::wipic::{WIPICIndirectPtr, WIPICWord};

use wie_backend::{Instant, System};
use wie_util::{ByteRead, ByteWrite, Result};

use crate::{
    WIPICMethodBody,
    api::graphics::GraphicsContextLayout,
    method::{ParamConverter, ResultConverter},
};

#[async_trait::async_trait]
pub trait WIPICContext: ByteRead + ByteWrite + Send + Sync {
    fn alloc_raw(&mut self, size: WIPICWord) -> Result<WIPICWord>;
    fn alloc(&mut self, size: WIPICWord) -> Result<WIPICIndirectPtr>;
    fn free(&mut self, memory: WIPICIndirectPtr) -> Result<()>;
    fn free_raw(&mut self, address: WIPICWord, size: WIPICWord) -> Result<()>;
    fn data_ptr(&self, memory: WIPICIndirectPtr) -> Result<WIPICWord>;
    async fn call_function(&mut self, address: WIPICWord, args: &[WIPICWord]) -> Result<WIPICWord>;
    fn system(&self) -> &System;
    fn spawn(&mut self, callback: WIPICMethodBody) -> Result<()>;
    async fn java_property(&self, name: &str) -> Result<Option<String>>;
    async fn get_resource_size(&self, name: &str) -> Result<Option<usize>>;
    async fn read_resource(&self, name: &str) -> Result<Vec<u8>>;
    fn set_timer(&mut self, due: Instant, callback: WIPICMethodBody);
    /// Where the platform's own headers put the fields of `MC_GrpContext`.
    fn graphics_context_layout(&self) -> GraphicsContextLayout;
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
pub mod test {
    use alloc::{
        boxed::Box,
        collections::{BTreeMap, VecDeque},
        format,
        string::String,
        sync::Arc,
        vec::Vec,
    };

    use wipi_types::wipic::{WIPICIndirectPtr, WIPICWord};

    use wie_backend::{Instant, System};
    use wie_util::{ByteRead, ByteWrite, Result, WieError};

    use super::{GraphicsContextLayout, WIPICContext, WIPICMethodBody};

    const TEST_MEMORY_SIZE: usize = 0x20000;
    const TEST_ALLOC_START: usize = 0x10000;
    const GLOBAL_DATA_BASE: u32 = 0x7fff0000;

    pub struct TestContext {
        memory: [u8; TEST_MEMORY_SIZE],
        global_data: [u8; 0x10000],
        last_alloc: usize,
        system: Option<System>,
        resources: Vec<(String, Vec<u8>)>,
        graphics_context_layout: GraphicsContextLayout,
        pub java_properties: BTreeMap<&'static str, String>,
        pub functions: Vec<(WIPICWord, Arc<WIPICMethodBody>)>,
        pub function_calls: Vec<(WIPICWord, Vec<WIPICWord>)>,
        pub timers: VecDeque<(Instant, WIPICMethodBody)>,
    }

    impl TestContext {
        #[allow(clippy::new_without_default)]
        pub fn new() -> Self {
            Self {
                memory: [0; TEST_MEMORY_SIZE],
                global_data: [0; 0x10000],
                last_alloc: TEST_ALLOC_START,
                system: None,
                resources: Vec::new(),
                graphics_context_layout: GraphicsContextLayout::Narrow,
                java_properties: BTreeMap::new(),
                functions: Vec::new(),
                function_calls: Vec::new(),
                timers: VecDeque::new(),
            }
        }

        pub fn with_system(system: System) -> Self {
            Self {
                memory: [0; TEST_MEMORY_SIZE],
                global_data: [0; 0x10000],
                last_alloc: TEST_ALLOC_START,
                system: Some(system),
                resources: Vec::new(),
                graphics_context_layout: GraphicsContextLayout::Narrow,
                java_properties: BTreeMap::new(),
                functions: Vec::new(),
                function_calls: Vec::new(),
                timers: VecDeque::new(),
            }
        }

        pub fn with_resource(mut self, name: &str, data: &[u8]) -> Self {
            self.resources.push((String::from(name), data.to_vec()));
            self
        }

        pub fn with_graphics_context_layout(mut self, layout: GraphicsContextLayout) -> Self {
            self.graphics_context_layout = layout;
            self
        }
    }

    #[async_trait::async_trait]
    impl WIPICContext for TestContext {
        fn alloc_raw(&mut self, size: WIPICWord) -> Result<WIPICWord> {
            let address = self.last_alloc;
            self.last_alloc += size as usize;

            Ok(address as WIPICWord)
        }

        fn alloc(&mut self, size: WIPICWord) -> Result<WIPICIndirectPtr> {
            Ok(WIPICIndirectPtr(Self::alloc_raw(self, size)?))
        }

        fn free(&mut self, _memory: WIPICIndirectPtr) -> Result<()> {
            Ok(())
        }

        fn free_raw(&mut self, _address: WIPICWord, _size: WIPICWord) -> Result<()> {
            Ok(())
        }

        fn data_ptr(&self, memory: WIPICIndirectPtr) -> Result<WIPICWord> {
            Ok(memory.0)
        }

        async fn call_function(&mut self, address: WIPICWord, args: &[WIPICWord]) -> Result<WIPICWord> {
            let callback = self.functions.iter().find(|(ptr, _)| *ptr == address).unwrap().1.clone();
            self.function_calls.push((address, args.to_vec()));
            let result = callback.call(self, args.to_vec().into_boxed_slice()).await?;
            Ok(result.results[0])
        }

        fn system(&self) -> &System {
            self.system.as_ref().unwrap()
        }

        fn spawn(&mut self, _callback: WIPICMethodBody) -> Result<()> {
            todo!()
        }

        async fn java_property(&self, name: &str) -> Result<Option<String>> {
            Ok(self.java_properties.get(name).cloned())
        }

        async fn get_resource_size(&self, name: &str) -> Result<Option<usize>> {
            Ok(self.resources.iter().find(|(x, _)| x == name).map(|(_, data)| data.len()))
        }

        async fn read_resource(&self, name: &str) -> Result<Vec<u8>> {
            self.resources
                .iter()
                .find(|(x, _)| x == name)
                .map(|(_, data)| data.clone())
                .ok_or_else(|| WieError::FatalError(format!("Missing test resource: {name}")))
        }

        fn set_timer(&mut self, due: Instant, callback: WIPICMethodBody) {
            self.timers.push_back((due, callback));
        }

        fn graphics_context_layout(&self) -> GraphicsContextLayout {
            self.graphics_context_layout
        }
    }

    impl ByteWrite for TestContext {
        fn write_bytes(&mut self, address: u32, data: &[u8]) -> wie_util::Result<()> {
            let (memory, offset) = if address >= GLOBAL_DATA_BASE {
                (&mut self.global_data[..], (address - GLOBAL_DATA_BASE) as usize)
            } else {
                (&mut self.memory[..], address as usize)
            };
            memory[offset..offset + data.len()].copy_from_slice(data);

            Ok(())
        }
    }

    impl ByteRead for TestContext {
        fn read_bytes(&self, address: u32, result: &mut [u8]) -> wie_util::Result<usize> {
            let (memory, offset) = if address >= GLOBAL_DATA_BASE {
                (&self.global_data[..], (address - GLOBAL_DATA_BASE) as usize)
            } else {
                (&self.memory[..], address as usize)
            };
            result.copy_from_slice(&memory[offset..offset + result.len()]);

            Ok(result.len())
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::{ResultConverter, test::TestContext};

    #[test]
    fn convert_u64_splits_low_and_high_words() {
        let mut context = TestContext::new();

        let result = <u64 as ResultConverter<u64>>::convert(&mut context, 0x1122_3344_5566_7788);

        assert_eq!(result.results, vec![0x5566_7788, 0x1122_3344]);
    }
}
