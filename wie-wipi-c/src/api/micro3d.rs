pub mod act_table;
pub mod atrans3i;
pub mod figure;
pub mod m3d;
pub mod render;
pub mod texture;
pub mod util3d;
pub mod vec3i;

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
    // Not usable: apps implement it as a plain alloc.
    realloc: WIPICWord,
    free: WIPICWord,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct IIstreamVtbl {
    read_sint8: WIPICWord,
    read_sint16: WIPICWord,
    read_sint32: WIPICWord,
    // All-or-nothing: on a short stream it sets the fail flag and reads nothing.
    read_bytes: WIPICWord,
    skip_bytes: WIPICWord,
    fail: WIPICWord,
}

async fn alloc(context: &mut dyn WIPICContext, allocator: WIPICWord, size: WIPICWord) -> Result<WIPICWord> {
    let interface: Interface = read_generic(context, allocator)?;
    let vtbl: IAllocatorVtbl = read_generic(context, interface.vtbl)?;
    context.call_function(vtbl.alloc, &[allocator, size]).await
}

async fn free(context: &mut dyn WIPICContext, allocator: WIPICWord, address: WIPICWord) -> Result<()> {
    let interface: Interface = read_generic(context, allocator)?;
    let vtbl: IAllocatorVtbl = read_generic(context, interface.vtbl)?;
    context.call_function(vtbl.free, &[allocator, address]).await?;
    Ok(())
}
