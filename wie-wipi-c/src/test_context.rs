use alloc::{
    boxed::Box,
    collections::{BTreeMap, VecDeque},
    format,
    string::String,
    sync::Arc,
    vec::Vec,
};

use core::result;

use wipi_types::wipic::{WIPICError, WIPICFramebuffer, WIPICIndirectPtr, WIPICWord};

use wie_backend::{Instant, System};
use wie_util::{ByteRead, ByteWrite, Result, WieError};

use crate::{WIPICAllocation, WIPICContext, WIPICMethodBody, WIPICMethodError, WIPICMethodResult, api::graphics::PixelOrder};

const TEST_MEMORY_SIZE: usize = 0x20000;
const TEST_ALLOC_START: usize = 0x10000;
const GLOBAL_DATA_BASE: u32 = 0x7fff0000;

#[track_caller]
pub fn guest_result<T>(result: WIPICMethodResult<T>) -> result::Result<T, WIPICError> {
    match result {
        Ok(value) => Ok(value),
        Err(WIPICMethodError::Code(code)) => Err(code),
        Err(WIPICMethodError::Fatal(error)) => panic!("Unexpected emulator error: {error}"),
    }
}

pub struct TestContext {
    memory: [u8; TEST_MEMORY_SIZE],
    global_data: [u8; 0x10000],
    last_alloc: usize,
    system: Option<System>,
    resources: Vec<(String, Vec<u8>)>,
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
}

#[async_trait::async_trait]
impl WIPICContext for TestContext {
    async fn screen_framebuffer(&mut self) -> Result<Option<WIPICFramebuffer>> {
        Ok(None)
    }

    fn alloc_raw(&mut self, size: WIPICWord) -> Result<WIPICWord> {
        let address = self.last_alloc;
        self.last_alloc += size as usize;

        Ok(address as WIPICWord)
    }

    fn alloc(&mut self, size: WIPICWord) -> Result<WIPICIndirectPtr> {
        Ok(WIPICIndirectPtr(Self::alloc_raw(self, size)?))
    }

    fn read_allocation(&self, memory: WIPICIndirectPtr) -> Result<Option<WIPICAllocation>> {
        Ok(Some(WIPICAllocation { address: memory.0, size: 0 }))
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
        let result = callback.call(self, args).await?;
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

    fn pixel_operation_order(&self) -> PixelOrder {
        PixelOrder::SourceFirst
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
