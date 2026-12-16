pub mod act_table;
pub mod atrans3i;
pub mod figure;
pub mod m3d;
pub mod render;
pub mod texture;
pub mod util3d;
pub mod vec3i;

use alloc::{vec, vec::Vec};

use bytemuck::{Pod, Zeroable};

use wie_util::{Result, read_generic};

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

// The app-supplied interfaces are a pointer to a function table (SDK mcgsr021_IAllocator.h, mcgsr021_IIstream.h).
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Interface {
    vtbl: WIPICWord,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct IAllocatorVtbl {
    alloc: WIPICWord,
    realloc: WIPICWord,
    free: WIPICWord,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct IIstreamVtbl {
    read_sint8: WIPICWord,
    read_sint16: WIPICWord,
    read_sint32: WIPICWord,
    read_bytes: WIPICWord,
    skip_bytes: WIPICWord,
    fail: WIPICWord,
}

// Guest address of the allocator interface an object was initialized with.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(transparent)]
struct IAllocator(WIPICWord);

impl IAllocator {
    async fn alloc(self, context: &mut dyn WIPICContext, size: WIPICWord) -> Result<WIPICWord> {
        let interface: Interface = read_generic(context, self.0)?;
        let vtbl: IAllocatorVtbl = read_generic(context, interface.vtbl)?;
        context.call_function(vtbl.alloc, &[self.0, size]).await
    }

    async fn free(self, context: &mut dyn WIPICContext, address: WIPICWord) -> Result<()> {
        let interface: Interface = read_generic(context, self.0)?;
        let vtbl: IAllocatorVtbl = read_generic(context, interface.vtbl)?;
        context.call_function(vtbl.free, &[self.0, address]).await?;
        Ok(())
    }
}

// A block from an object's allocator holding a loaded file.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Block {
    address: WIPICWord,
    length: WIPICWord,
}

impl Block {
    /// The file's bytes, or None if no file is loaded.
    fn read(self, context: &dyn WIPICContext) -> Result<Option<Vec<u8>>> {
        if self.address == 0 {
            return Ok(None);
        }
        let mut data = vec![0; self.length as usize];
        context.read_bytes(self.address, &mut data)?;
        Ok(Some(data))
    }
}

/// Copies the rest of `stream` into a new block from `allocator`, or returns None if the stream is empty or the
/// allocation fails.
async fn load_stream(context: &mut dyn WIPICContext, allocator: IAllocator, stream: WIPICWord) -> Result<Option<Block>> {
    // The files carry no total length and readBytes reads nothing on a short stream, so the stream is read a byte
    // at a time. Apps' readSint8 returns 0 past the end, so only a 0 needs the fail flag to tell it from data.
    let interface: Interface = read_generic(context, stream)?;
    let vtbl: IIstreamVtbl = read_generic(context, interface.vtbl)?;
    let mut data = Vec::new();
    loop {
        let byte = context.call_function(vtbl.read_sint8, &[stream]).await? as u8;
        if byte == 0 && context.call_function(vtbl.fail, &[stream]).await? != 0 {
            break;
        }
        data.push(byte);
    }
    if data.is_empty() {
        return Ok(None);
    }

    let address = allocator.alloc(context, data.len() as WIPICWord).await?;
    if address == 0 {
        return Ok(None);
    }
    context.write_bytes(address, &data)?;
    Ok(Some(Block {
        address,
        length: data.len() as WIPICWord,
    }))
}
