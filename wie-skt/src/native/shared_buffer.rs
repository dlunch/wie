use bytemuck::{Pod, Zeroable};
use wipi_types::wipic::WIPICError;

use wie_util::{Result, WieError, read_generic, read_null_terminated_string_bytes, write_generic, write_null_terminated_string_bytes};
use wie_wipi_c::{WIPICContext, WIPICMethodResult};

use super::context::SHARED_BUFFERS;

// The public SKT handle points directly to the shared bytes following this header.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SharedBuffer {
    next: u32,
    size: u32,
    allocation_size: u32,
}

fn find(context: &dyn WIPICContext, name: &[u8]) -> Result<u32> {
    let mut ptr = read_generic::<u32, _>(context, SHARED_BUFFERS)?;
    while ptr != 0 {
        let header: SharedBuffer = read_generic(context, ptr)?;
        let data = ptr + size_of::<SharedBuffer>() as u32;
        if read_null_terminated_string_bytes(context, data + header.size)? == name {
            return Ok(data);
        }
        ptr = header.next;
    }
    Ok(0)
}

pub async fn create(context: &mut dyn WIPICContext, name: u32, size: i32) -> Result<u32> {
    tracing::debug!("MC_knlCreateSharedBuf({name:#x}, {size})");
    let name = read_null_terminated_string_bytes(context, name)?;
    if size <= 0 || find(context, &name)? != 0 {
        return Ok(0);
    }
    let size = size as u32;
    let Some(total) = u32::try_from(name.len())
        .ok()
        .and_then(|len| len.checked_add(size))
        .and_then(|n| n.checked_add(size_of::<SharedBuffer>() as u32 + 1))
    else {
        return Ok(0);
    };
    let ptr = match context.alloc_raw(total) {
        Ok(ptr) => ptr,
        Err(WieError::AllocationFailure) => return Ok(0),
        Err(e) => return Err(e),
    };
    let next = read_generic(context, SHARED_BUFFERS)?;
    write_generic(
        context,
        ptr,
        SharedBuffer {
            next,
            size,
            allocation_size: total,
        },
    )?;
    let data = ptr + size_of::<SharedBuffer>() as u32;
    write_null_terminated_string_bytes(context, data + size, &name)?;
    write_generic(context, SHARED_BUFFERS, ptr)?;
    Ok(data)
}

pub async fn get(context: &mut dyn WIPICContext, name: u32) -> Result<u32> {
    tracing::debug!("MC_knlGetSharedBuf({name:#x})");
    find(context, &read_null_terminated_string_bytes(context, name)?)
}

pub async fn destroy(context: &mut dyn WIPICContext, buffer: u32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_knlDestroySharedBuf({buffer:#x})");
    let mut link = SHARED_BUFFERS;
    loop {
        let ptr: u32 = read_generic(context, link)?;
        if ptr == 0 {
            return Err(WIPICError::Invalid.into());
        }
        let header: SharedBuffer = read_generic(context, ptr)?;
        if ptr + size_of::<SharedBuffer>() as u32 == buffer {
            write_generic(context, link, header.next)?;
            context.free_raw(ptr, header.allocation_size)?;
            return Ok(0);
        }
        link = ptr + core::mem::offset_of!(SharedBuffer, next) as u32;
    }
}
