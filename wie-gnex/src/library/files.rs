use alloc::{string::String, vec, vec::Vec};

use encoding_rs::EUC_KR;
use wie_backend::System;
use wie_util::Result;

use super::memory::{cells, int_bytes, media, put_int_bytes, range, string, writable};
use crate::vm::Vm;

struct OpenFile {
    name: String,
    offset: usize,
    read_only: bool,
}

#[derive(Default)]
pub struct Files {
    open: [Option<OpenFile>; 15],
}

impl Files {
    pub async fn call(&mut self, name: &str, a: &[i32], vm: &mut Vm, system: &System) -> Result<i32> {
        let fs = system.filesystem();
        if name == "FileGetFreeSpace" {
            // Match the 16 MiB per-app capacity reported by the WIPI file API.
            return Ok((16u64 * 1024 * 1024).saturating_sub(fs.usage().await?) as i32);
        }
        let width = if vm.gnex { 4 } else { 2 };
        if matches!(name, "GetUserNV" | "PutUserNV") {
            let Some(size) = (a[1] as usize).checked_mul(width) else { return Ok(0) };
            let mut bytes = int_bytes(vm, a[0], 0, size)?;
            if name == "GetUserNV" {
                bytes.fill(0);
                fs.read("usernv.sys", 0, size, &mut bytes).await?;
                put_int_bytes(vm, a[0], 0, &bytes)?;
            } else {
                fs.write("usernv.sys", 0, &bytes).await?;
            }
            return Ok(0);
        }
        if matches!(name, "FileTest" | "FileOpen" | "FileDel") {
            let filename = EUC_KR.decode_without_bom_handling(string(vm, a[0])?).0.replace('\\', "/").to_lowercase();
            if !fs.is_valid_path(&filename) {
                return Ok(-1);
            }
            let size = fs.size(&filename).await?;
            match name {
                "FileTest" => return Ok(if size.is_some() { 1 } else { -1 }),
                "FileDel" => return Ok(if fs.remove(&filename).await? { 1 } else { -1 }),
                _ => {
                    let Some((id, slot)) = self.open.iter_mut().enumerate().find(|(_, s)| s.is_none()) else {
                        return Ok(-1);
                    };
                    let offset = match (a[1], size) {
                        (2, None) if fs.truncate(&filename, 0).await? => 0,
                        (1 | 3, Some(_)) => 0,
                        (4, Some(len)) => len,
                        _ => return Ok(-1),
                    };
                    *slot = Some(OpenFile {
                        name: filename,
                        offset,
                        read_only: a[1] == 3,
                    });
                    return Ok(id as i32);
                }
            }
        }
        let Some(slot) = self.open.get_mut(a[0] as usize) else { return Ok(-1) };
        let Some(file) = slot else { return Ok(-1) };
        match name {
            "FileClose" => {
                *slot = None;
                Ok(1)
            }
            "FileSeek" => {
                let base = match a[2] {
                    1 => 0,
                    2 => file.offset,
                    3 => fs.size(&file.name).await?.unwrap_or(0),
                    _ => return Ok(-1),
                };
                let Some(pos) = base.checked_add_signed(a[1] as isize) else {
                    return Ok(-1);
                };
                file.offset = pos;
                Ok(1)
            }
            "FileWriteInt" | "FileWriteMedia" => {
                if file.read_only {
                    return Ok(-1);
                }
                let ints;
                let data = if name == "FileWriteInt" {
                    let Some(n) = (a[2] as usize).checked_mul(width) else { return Ok(-1) };
                    ints = int_bytes(vm, a[1], 0, n)?;
                    &ints[..]
                } else {
                    let buf = media(vm, a[1])?;
                    &buf[range(a[2], a[3] as usize, buf.len())?]
                };
                let count = fs.write(&file.name, file.offset, data).await?;
                file.offset += count;
                Ok(count as i32)
            }
            "FileReadInt" | "FileReadMedia" => {
                let (address, offset, size) = if name == "FileReadInt" {
                    let Some(count) = (a[2] as usize).checked_mul(width) else {
                        return Ok(-1);
                    };
                    cells(vm, a[1], a[2] as usize)?;
                    (a[1], 0, count)
                } else {
                    range(a[2], a[3] as usize, media(vm, a[1])?.len())?;
                    (a[1], a[2], a[3] as usize)
                };
                let mut buffer: Vec<u8> = vec![0; size];
                let Some(n) = fs.read(&file.name, file.offset, size, &mut buffer).await? else {
                    return Ok(-1);
                };
                if name == "FileReadInt" {
                    put_int_bytes(vm, address, 0, &buffer[..n])?;
                } else {
                    writable(vm, address)?[offset as usize..offset as usize + n].copy_from_slice(&buffer[..n]);
                }
                file.offset += n;
                Ok(n as i32)
            }
            _ => unreachable!(),
        }
    }
}
