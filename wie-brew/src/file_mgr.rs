use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wie_backend::FilesystemOverlay;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, read_null_terminated_string_bytes, write_generic};

use crate::{
    Context, Method, Object, allocate,
    file::{self, AEE_MAX_FILE_NAME, OFM_APPEND, OFM_CREATE, OFM_READ, OFM_READWRITE, path},
    sdk::{EFAILED, SUCCESS},
};

const OFM_NO_BUFFER: u32 = 0x8000;
const EFILENOEXISTS: u32 = 0x101;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FileMgr {
    base: Object,
    file_vt: u32,
}

pub fn new(core: &mut ArmCore, vt: u32, file_vt: u32) -> Result<u32> {
    allocate(
        core,
        FileMgr {
            base: Object { vt, refs: 1 },
            file_vt,
        },
    )
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    open_file,
    get_info,
    remove,
    mk_dir,
    rm_dir,
    test,
    get_free_space,
    get_last_error,
    enum_init,
    enum_next,
    rename,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IFILEMGR_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IFILEMGR_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<FileMgr>() as u32)?;
    }
    Ok(refs)
}

async fn open_file(core: &mut ArmCore, ctx: &mut Context, this: u32, name: u32, mode: u32) -> Result<u32> {
    tracing::debug!("IFILEMGR_OpenFile({this:#x}, {name:#x}, {mode:#x})");
    let bytes = read_null_terminated_string_bytes(core, name)?;
    let path = path(&bytes);
    let fs = ctx.system.filesystem();
    if bytes.len() >= AEE_MAX_FILE_NAME || !fs.is_valid_path(&path) {
        return Ok(0);
    }
    let mode = mode & !OFM_NO_BUFFER;
    let size = fs.size(&path).await?;
    let position = match (mode, size) {
        (OFM_READ | OFM_READWRITE, Some(_)) => 0,
        (OFM_APPEND, Some(size)) => size as u32,
        (OFM_CREATE, None) if fs.truncate(&path, 0).await? => 0,
        _ => return Ok(0),
    };
    let manager: FileMgr = read_generic(core, this)?;
    file::new(core, manager.file_vt, &bytes, position, mode)
}

async fn get_info(core: &mut ArmCore, ctx: &mut Context, this: u32, name: u32, info: u32) -> Result<u32> {
    tracing::debug!("IFILEMGR_GetInfo({this:#x}, {name:#x}, {info:#x})");
    let bytes = read_null_terminated_string_bytes(core, name)?;
    let path = path(&bytes);
    let fs = ctx.system.filesystem();
    file::write_info(core, fs, &path, &bytes, info).await
}

async fn remove(core: &mut ArmCore, ctx: &mut Context, this: u32, name: u32) -> Result<u32> {
    tracing::debug!("IFILEMGR_Remove({this:#x}, {name:#x})");
    let bytes = read_null_terminated_string_bytes(core, name)?;
    let path = path(&bytes);
    let fs = ctx.system.filesystem();
    Ok(if fs.remove(&path).await? { SUCCESS } else { EFILENOEXISTS })
}

stub!(mk_dir, "IFILEMGR_MkDir", (this, name), EFAILED);

stub!(rm_dir, "IFILEMGR_RmDir", (this, name), EFAILED);

async fn test(core: &mut ArmCore, ctx: &mut Context, this: u32, name: u32) -> Result<u32> {
    tracing::debug!("IFILEMGR_Test({this:#x}, {name:#x})");
    let bytes = read_null_terminated_string_bytes(core, name)?;
    let path = path(&bytes);
    let fs = ctx.system.filesystem();
    Ok(if fs.exists(&path).await? || fs.is_directory(&path).await? {
        SUCCESS
    } else {
        EFILENOEXISTS
    })
}

async fn get_free_space(core: &mut ArmCore, ctx: &mut Context, this: u32, total: u32) -> Result<u32> {
    tracing::debug!("IFILEMGR_GetFreeSpace({this:#x}, {total:#x})");
    if total != 0 {
        write_generic(core, total, FilesystemOverlay::CAPACITY as u32)?;
    }
    Ok(FilesystemOverlay::CAPACITY.saturating_sub(ctx.system.filesystem().usage().await?) as u32)
}

stub!(get_last_error, "IFILEMGR_GetLastError", (this), EFAILED);

stub!(enum_init, "IFILEMGR_EnumInit", (this, directory, directories), EFAILED);

stub!(enum_next, "IFILEMGR_EnumNext", (this, info), EFAILED);

stub!(rename, "IFILEMGR_Rename", (this, old_name, new_name), EFAILED);
