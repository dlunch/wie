use alloc::string::String;
use core::mem::size_of;

use bytemuck::{Pod, Zeroable};
use encoding_rs::EUC_KR;

use wie_backend::FilesystemOverlay;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, ByteWrite, Result, read_generic, write_generic};

use crate::{
    Context, Method, Object, allocate,
    sdk::{EFAILED, SUCCESS},
};

pub const OFM_READ: u32 = 1;
pub const OFM_READWRITE: u32 = 2;
pub const OFM_CREATE: u32 = 4;
pub const OFM_APPEND: u32 = 8;
pub const AEE_MAX_FILE_NAME: usize = 64;
const AEE_FA_DIR: u8 = 2;
const _SEEK_START: u32 = 0;
const _SEEK_END: u32 = 1;
const _SEEK_CURRENT: u32 = 2;
const BUFFER_SIZE: usize = 8192;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct File {
    base: Object,
    name: [u8; AEE_MAX_FILE_NAME],
    mode: u32,
    position: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FileInfo {
    attributes: u8,
    padding: [u8; 3],
    creation_date: u32,
    size: u32,
    name: [u8; AEE_MAX_FILE_NAME],
}

impl File {
    fn name(&self) -> &[u8] {
        let end = self.name.iter().position(|&b| b == 0).unwrap_or(self.name.len());
        &self.name[..end]
    }
}

pub fn new(core: &mut ArmCore, vt: u32, name: &[u8], position: u32, mode: u32) -> Result<u32> {
    let mut file = File {
        base: Object { vt, refs: 1 },
        position,
        mode,
        name: [0; AEE_MAX_FILE_NAME],
    };
    file.name[..name.len()].copy_from_slice(name);
    allocate(core, file)
}
pub async fn write_info(core: &mut ArmCore, fs: &FilesystemOverlay, path: &str, name: &[u8], out: u32) -> Result<u32> {
    let (attributes, size) = if let Some(size) = fs.size(path).await? {
        (0, size as u32)
    } else if path.is_empty() || fs.is_directory(path).await? {
        (AEE_FA_DIR, 0)
    } else {
        return Ok(EFAILED);
    };
    let name = name.rsplit(|&b| matches!(b, b'/' | b'\\')).next().unwrap_or_default();
    if name.len() >= AEE_MAX_FILE_NAME || out == 0 {
        return Ok(EFAILED);
    }
    let mut info = FileInfo {
        attributes,
        size,
        ..FileInfo::zeroed()
    };
    info.name[..name.len()].copy_from_slice(name);
    write_generic(core, out, info)?;
    Ok(SUCCESS)
}

pub fn path(bytes: &[u8]) -> String {
    let mut name = EUC_KR.decode_without_bom_handling(bytes).0.replace('\\', "/");
    name.make_ascii_lowercase();
    name
}

pub const METHODS: &[Method] = methods![add_ref, release, readable, read, cancel, write, get_info, seek, truncate];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IFile.AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IFile.Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<File>() as u32)?;
    }
    Ok(refs)
}

stub!(readable, "IFile.Readable", (this, callback, user));

async fn read(core: &mut ArmCore, ctx: &mut Context, this: u32, data: u32, size: u32) -> Result<u32> {
    tracing::debug!("IFile.Read({this:#x}, {data:#x}, {size:#x})");
    let mut file: File = read_generic(core, this)?;
    let fs = ctx.system.filesystem();
    let path = path(file.name());
    let size_in_file = fs.size(&path).await?.unwrap_or(0);
    let length = size_in_file
        .saturating_sub(file.position as usize)
        .min(size.min(u32::MAX - file.position) as usize);

    let mut buffer = [0; BUFFER_SIZE];
    let mut transferred = 0;
    while transferred < length {
        let chunk = buffer.len().min(length - transferred);
        let Some(address) = data.checked_add(transferred as u32) else { break };
        let count = fs.read(&path, file.position as usize, chunk, &mut buffer).await?.unwrap_or(0);
        core.write_bytes(address, &buffer[..count])?;
        file.position += count as u32;
        transferred += count;
        write_generic(core, this, file)?;
        if count < chunk {
            break;
        }
    }
    Ok(transferred as u32)
}

stub!(cancel, "IFile.Cancel", (this, callback, user));

async fn write(core: &mut ArmCore, ctx: &mut Context, this: u32, data: u32, size: u32) -> Result<u32> {
    tracing::debug!("IFile.Write({this:#x}, {data:#x}, {size:#x})");
    let mut file: File = read_generic(core, this)?;
    let fs = ctx.system.filesystem();
    let path = path(file.name());
    if file.mode == OFM_READ {
        return Ok(0);
    }
    let length = size.min(u32::MAX - file.position) as usize;

    let mut buffer = [0; BUFFER_SIZE];
    let mut transferred = 0;
    while transferred < length {
        let chunk = buffer.len().min(length - transferred);
        let Some(address) = data.checked_add(transferred as u32) else { break };
        core.read_bytes(address, &mut buffer[..chunk])?;
        let count = fs.write(&path, file.position as usize, &buffer[..chunk]).await?;
        file.position += count as u32;
        transferred += count;
        write_generic(core, this, file)?;
        if count < chunk {
            break;
        }
    }
    Ok(transferred as u32)
}

async fn get_info(core: &mut ArmCore, ctx: &mut Context, this: u32, info: u32) -> Result<u32> {
    tracing::debug!("IFile.GetInfo({this:#x}, {info:#x})");
    let file: File = read_generic(core, this)?;
    write_info(core, ctx.system.filesystem(), &path(file.name()), file.name(), info).await
}

async fn seek(core: &mut ArmCore, ctx: &mut Context, this: u32, origin: u32, offset: u32) -> Result<u32> {
    tracing::debug!("IFile.Seek({this:#x}, {origin:#x}, {offset:#x})");
    let mut file: File = read_generic(core, this)?;
    let fs = ctx.system.filesystem();
    let path = path(file.name());
    if origin == _SEEK_CURRENT && offset == 0 {
        return Ok(file.position);
    }
    let size = fs.size(&path).await?.unwrap_or(0);
    let origin = match origin {
        _SEEK_START => 0,
        _SEEK_END => size as u32,
        _SEEK_CURRENT => file.position,
        _ => return Ok(EFAILED),
    };
    let Some(position) = origin.checked_add_signed(offset as i32) else {
        return Ok(EFAILED);
    };
    if position as usize > size && (file.mode == OFM_READ || !fs.truncate(&path, position as usize).await?) {
        return Ok(EFAILED);
    }
    file.position = position;
    write_generic(core, this, file)?;
    Ok(SUCCESS)
}

async fn truncate(core: &mut ArmCore, ctx: &mut Context, this: u32, length: u32) -> Result<u32> {
    tracing::debug!("IFile.Truncate({this:#x}, {length:#x})");
    let mut file: File = read_generic(core, this)?;
    let fs = ctx.system.filesystem();
    let path = path(file.name());
    if file.mode == OFM_READ || !fs.truncate(&path, length as usize).await? {
        return Ok(EFAILED);
    }
    file.position = 0;
    write_generic(core, this, file)?;
    Ok(SUCCESS)
}
