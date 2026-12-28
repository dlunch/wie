use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, read_null_terminated_string_bytes};

use crate::{
    Context, Method, Object, allocate, database,
    file::{AEE_MAX_FILE_NAME, path},
};

const EBADFILENAME: u32 = 0x103;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DbMgr {
    base: Object,
    database_vt: u32,
    record_vt: u32,
}

pub fn new(core: &mut ArmCore, vt: u32, database_vt: u32, record_vt: u32) -> Result<u32> {
    allocate(
        core,
        DbMgr {
            base: Object { vt, refs: 1 },
            database_vt,
            record_vt,
        },
    )
}

pub const METHODS: &[Method] = methods![add_ref, release, open_database, remove];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDBMGR_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDBMGR_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<DbMgr>() as u32)?;
    }
    Ok(refs)
}

#[allow(clippy::too_many_arguments)]
async fn open_database(core: &mut ArmCore, ctx: &mut Context, this: u32, name: u32, create: u32, min_size: u32, min_records: u32) -> Result<u32> {
    tracing::debug!("IDBMGR_OpenDatabase({this:#x}, {name:#x}, {create:#x}, {min_size:#x}, {min_records:#x})");
    let bytes = read_null_terminated_string_bytes(core, name)?;
    if bytes.len() >= AEE_MAX_FILE_NAME {
        return Ok(0);
    }
    let path = path(&bytes);
    let system = &ctx.system;
    let platform = system.platform();
    if create != 0 {
        platform.database_repository().create(&path, system.pid()).await?;
    } else if !platform.database_repository().exists(&path, system.pid()).await? {
        return Ok(0);
    }
    let manager: DbMgr = read_generic(core, this)?;
    database::new(core, manager.database_vt, manager.record_vt, &bytes)
}

stub!(remove, "IDBMGR_Remove", (this, name), EBADFILENAME);
