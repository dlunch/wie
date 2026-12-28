use alloc::{string::String, vec, vec::Vec};

use encoding_rs::EUC_KR;

use wie_backend::FilesystemOverlay;
use wie_util::{Result, WieError};

use super::{
    Context, R_FAIL,
    memory::{cells, int_bytes, put_int_bytes, string},
};
use crate::vm::Vm;

// The script's user non-volatile memory, which GetUserNV and PutUserNV read and write.
const USER_NV_FILE: &str = "usernv.sys";

struct OpenFile {
    name: String,
    offset: usize,
    read_only: bool,
}

#[derive(Default)]
pub struct Files {
    open: [Option<OpenFile>; 15],
}

/// Reports a host storage failure to the script as the API's `failure` result instead of stopping it.
pub async fn recover_storage_failure<T>(name: &str, failure: T, operation: impl Future<Output = Result<T>>) -> Result<T> {
    match operation.await {
        Err(WieError::Storage(error)) => {
            tracing::debug!("{name} storage failure: {error:?}");
            Ok(failure)
        }
        result => result,
    }
}

/// A script file name as a host path, or `None` when the host rejects it.
fn path(fs: &FilesystemOverlay, vm: &Vm, name: i32) -> Result<Option<String>> {
    let path = EUC_KR.decode_without_bom_handling(string(vm, name)?).0.replace('\\', "/").to_lowercase();
    Ok(fs.is_valid_path(&path).then_some(path))
}

/// The contents of the file a script names, or `None` when there is no such file.
pub async fn read_file(context: &Context<'_>, name: i32) -> Result<Option<Vec<u8>>> {
    let fs = context.system.filesystem();
    let Some(path) = path(fs, context.vm, name)? else {
        return Ok(None);
    };
    let Some(size) = fs.size(&path).await? else {
        return Ok(None);
    };
    let mut data = vec![0; size];
    fs.read(&path, 0, size, &mut data).await?;
    Ok(Some(data))
}

pub async fn file_get_free_space(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("FileGetFreeSpace()");

    recover_storage_failure("FileGetFreeSpace", R_FAIL, async {
        // Match the 16 MiB per-app capacity reported by the WIPI file API.
        Ok((16u64 * 1024 * 1024).saturating_sub(context.system.filesystem().usage().await?) as i32)
    })
    .await
}

pub async fn file_get_info(context: &mut Context<'_>, name: i32, info: i32) -> Result<i32> {
    tracing::debug!("FileGetInfo({name}, {info})");

    recover_storage_failure("FileGetInfo", R_FAIL, async {
        let fs = context.system.filesystem();
        let Some(path) = path(fs, context.vm, name)? else {
            return Ok(R_FAIL);
        };
        let Some(size) = fs.size(&path).await? else {
            return Ok(R_FAIL);
        };
        // The creation year, month and day are 0 for a file without a creation time.
        let values = [size as i32, 0, 0, 0];
        let slots = cells(context.vm, info, values.len())?;
        context.vm.cells[slots].copy_from_slice(&values);
        Ok(1)
    })
    .await
}

pub async fn get_user_nv(context: &mut Context<'_>, buffer: i32, ints: i32) -> Result<()> {
    tracing::debug!("GetUserNV({buffer}, {ints})");

    recover_storage_failure("GetUserNV", (), async {
        let Some(size) = (ints as usize).checked_mul(if context.vm.gnex { 4 } else { 2 }) else {
            return Ok(());
        };
        let mut bytes = int_bytes(context.vm, buffer, 0, size)?;
        bytes.fill(0);
        context.system.filesystem().read(USER_NV_FILE, 0, size, &mut bytes).await?;
        put_int_bytes(context.vm, buffer, 0, &bytes)
    })
    .await
}

pub async fn put_user_nv(context: &mut Context<'_>, buffer: i32, ints: i32) -> Result<()> {
    tracing::debug!("PutUserNV({buffer}, {ints})");

    recover_storage_failure("PutUserNV", (), async {
        let Some(size) = (ints as usize).checked_mul(if context.vm.gnex { 4 } else { 2 }) else {
            return Ok(());
        };
        let bytes = int_bytes(context.vm, buffer, 0, size)?;
        context.system.filesystem().write(USER_NV_FILE, 0, &bytes).await?;
        Ok(())
    })
    .await
}

pub async fn dir_test(context: &mut Context<'_>, name: i32) -> Result<i32> {
    tracing::debug!("DirTest({name})");

    recover_storage_failure("DirTest", R_FAIL, async {
        let fs = context.system.filesystem();
        let Some(path) = path(fs, context.vm, name)? else {
            return Ok(R_FAIL);
        };
        Ok(if fs.is_directory(&path).await? { 1 } else { R_FAIL })
    })
    .await
}

pub async fn file_make_dir(context: &mut Context<'_>, name: i32) -> Result<i32> {
    tracing::debug!("FileMakeDir({name})");

    recover_storage_failure("FileMakeDir", R_FAIL, async {
        let fs = context.system.filesystem();
        let Some(path) = path(fs, context.vm, name)? else {
            return Ok(R_FAIL);
        };
        Ok(if fs.create_directory(&path).await? { 1 } else { R_FAIL })
    })
    .await
}

pub async fn file_remove_dir(context: &mut Context<'_>, name: i32) -> Result<i32> {
    tracing::debug!("FileRemoveDir({name})");

    recover_storage_failure("FileRemoveDir", R_FAIL, async {
        let fs = context.system.filesystem();
        let Some(path) = path(fs, context.vm, name)? else {
            return Ok(R_FAIL);
        };
        Ok(if fs.remove_directory(&path).await? { 1 } else { R_FAIL })
    })
    .await
}

pub async fn file_test(context: &mut Context<'_>, name: i32) -> Result<i32> {
    tracing::debug!("FileTest({name})");

    recover_storage_failure("FileTest", R_FAIL, async {
        let fs = context.system.filesystem();
        let Some(path) = path(fs, context.vm, name)? else {
            return Ok(R_FAIL);
        };
        Ok(if fs.size(&path).await?.is_some() { 1 } else { R_FAIL })
    })
    .await
}

pub async fn file_del(context: &mut Context<'_>, name: i32) -> Result<i32> {
    tracing::debug!("FileDel({name})");

    recover_storage_failure("FileDel", R_FAIL, async {
        let fs = context.system.filesystem();
        let Some(path) = path(fs, context.vm, name)? else {
            return Ok(R_FAIL);
        };
        Ok(if fs.remove(&path).await? { 1 } else { R_FAIL })
    })
    .await
}

pub async fn file_open(context: &mut Context<'_>, name: i32, mode: i32) -> Result<i32> {
    tracing::debug!("FileOpen({name}, {mode})");

    recover_storage_failure("FileOpen", R_FAIL, async {
        let fs = context.system.filesystem();
        let Some(path) = path(fs, context.vm, name)? else {
            return Ok(R_FAIL);
        };
        let size = fs.size(&path).await?;
        let Some((id, slot)) = context.library.files.open.iter_mut().enumerate().find(|(_, s)| s.is_none()) else {
            return Ok(R_FAIL);
        };
        let offset = match (mode, size) {
            (2, None) if fs.truncate(&path, 0).await? => 0,
            (1 | 3, Some(_)) => 0,
            (4, Some(len)) => len,
            _ => return Ok(R_FAIL),
        };
        *slot = Some(OpenFile {
            name: path,
            offset,
            read_only: mode == 3,
        });
        Ok(id as i32)
    })
    .await
}

pub async fn file_close(context: &mut Context<'_>, handle: i32) -> Result<i32> {
    tracing::debug!("FileClose({handle})");

    let closed = context.library.files.open.get_mut(handle as usize).and_then(Option::take);
    Ok(if closed.is_some() { 1 } else { R_FAIL })
}

pub async fn file_seek(context: &mut Context<'_>, handle: i32, offset: i32, origin: i32) -> Result<i32> {
    tracing::debug!("FileSeek({handle}, {offset}, {origin})");

    recover_storage_failure("FileSeek", R_FAIL, async {
        let Some(file) = context.library.files.open.get_mut(handle as usize).and_then(Option::as_mut) else {
            return Ok(R_FAIL);
        };
        let base = match origin {
            1 => 0,
            2 => file.offset,
            3 => context.system.filesystem().size(&file.name).await?.unwrap_or(0),
            _ => return Ok(R_FAIL),
        };
        let Some(position) = base.checked_add_signed(offset as isize) else {
            return Ok(R_FAIL);
        };
        file.offset = position;
        Ok(1)
    })
    .await
}

pub async fn file_write_int(context: &mut Context<'_>, handle: i32, buffer: i32, ints: i32) -> Result<i32> {
    tracing::debug!("FileWriteInt({handle}, {buffer}, {ints})");

    recover_storage_failure("FileWriteInt", R_FAIL, async {
        let Some(file) = context.library.files.open.get_mut(handle as usize).and_then(Option::as_mut) else {
            return Ok(R_FAIL);
        };
        if file.read_only {
            return Ok(R_FAIL);
        }
        let Some(size) = (ints as usize).checked_mul(if context.vm.gnex { 4 } else { 2 }) else {
            return Ok(R_FAIL);
        };
        let data = int_bytes(context.vm, buffer, 0, size)?;
        let count = context.system.filesystem().write(&file.name, file.offset, &data).await?;
        file.offset += count;
        Ok(count as i32)
    })
    .await
}

pub async fn file_write_media(context: &mut Context<'_>, handle: i32, media: i32, position: i32, size: i32) -> Result<i32> {
    tracing::debug!("FileWriteMedia({handle}, {media}, {position}, {size})");

    recover_storage_failure("FileWriteMedia", R_FAIL, async {
        let Some(file) = context.library.files.open.get_mut(handle as usize).and_then(Option::as_mut) else {
            return Ok(R_FAIL);
        };
        if file.read_only {
            return Ok(R_FAIL);
        }
        let bytes = context.vm.media.byte_range(media, position, size as usize)?;
        let count = context
            .system
            .filesystem()
            .write(&file.name, file.offset, &context.vm.media.bytes[bytes])
            .await?;
        file.offset += count;
        Ok(count as i32)
    })
    .await
}

pub async fn file_read_int(context: &mut Context<'_>, handle: i32, buffer: i32, ints: i32) -> Result<i32> {
    tracing::debug!("FileReadInt({handle}, {buffer}, {ints})");

    recover_storage_failure("FileReadInt", R_FAIL, async {
        let Some(file) = context.library.files.open.get_mut(handle as usize).and_then(Option::as_mut) else {
            return Ok(R_FAIL);
        };
        let Some(size) = (ints as usize).checked_mul(if context.vm.gnex { 4 } else { 2 }) else {
            return Ok(R_FAIL);
        };
        cells(context.vm, buffer, ints as usize)?;
        let mut data = vec![0; size];
        let Some(count) = context.system.filesystem().read(&file.name, file.offset, size, &mut data).await? else {
            return Ok(R_FAIL);
        };
        put_int_bytes(context.vm, buffer, 0, &data[..count])?;
        file.offset += count;
        Ok(count as i32)
    })
    .await
}

pub async fn file_read_media(context: &mut Context<'_>, handle: i32, media: i32, position: i32, size: i32) -> Result<i32> {
    tracing::debug!("FileReadMedia({handle}, {media}, {position}, {size})");

    recover_storage_failure("FileReadMedia", R_FAIL, async {
        let Some(file) = context.library.files.open.get_mut(handle as usize).and_then(Option::as_mut) else {
            return Ok(R_FAIL);
        };
        let destination = context.vm.media.byte_range(media, position, size as usize)?;
        let mut data = vec![0; destination.len()];
        let Some(count) = context.system.filesystem().read(&file.name, file.offset, data.len(), &mut data).await? else {
            return Ok(R_FAIL);
        };
        context.vm.media.bytes[destination.start..destination.start + count].copy_from_slice(&data[..count]);
        file.offset += count;
        Ok(count as i32)
    })
    .await
}
