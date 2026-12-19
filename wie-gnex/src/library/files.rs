use alloc::{string::String, vec, vec::Vec};

use encoding_rs::EUC_KR;
use wie_backend::System;
use wie_util::Result;

use super::abi::FileFn;
use super::memory::{cells, int_bytes, put_int_bytes, string};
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
    pub async fn call(&mut self, op: FileFn, a: &[i32], vm: &mut Vm, system: &System) -> Result<i32> {
        use FileFn::*;

        let fs = system.filesystem();
        let width = if vm.gnex { 4 } else { 2 };
        match op {
            FileGetFreeSpace => {
                // Match the 16 MiB per-app capacity reported by the WIPI file API.
                Ok((16u64 * 1024 * 1024).saturating_sub(fs.usage().await?) as i32)
            }
            GetUserNV | PutUserNV => {
                let Some(size) = (a[1] as usize).checked_mul(width) else { return Ok(0) };
                let mut bytes = int_bytes(vm, a[0], 0, size)?;
                if op == GetUserNV {
                    bytes.fill(0);
                    fs.read("usernv.sys", 0, size, &mut bytes).await?;
                    put_int_bytes(vm, a[0], 0, &bytes)?;
                } else {
                    fs.write("usernv.sys", 0, &bytes).await?;
                }
                Ok(0)
            }
            FileOpen | FileTest | FileDel | DirTest | FileMakeDir | FileRemoveDir => {
                let filename = EUC_KR.decode_without_bom_handling(string(vm, a[0])?).0.replace('\\', "/").to_lowercase();
                if !fs.is_valid_path(&filename) {
                    return Ok(-1);
                }
                if op == DirTest {
                    return Ok(if fs.is_directory(&filename).await? { 1 } else { -1 });
                }
                if op == FileMakeDir {
                    return Ok(if fs.create_directory(&filename).await? { 1 } else { -1 });
                }
                if op == FileRemoveDir {
                    return Ok(if fs.remove_directory(&filename).await? { 1 } else { -1 });
                }
                let size = fs.size(&filename).await?;
                if op == FileTest {
                    return Ok(if size.is_some() { 1 } else { -1 });
                }
                if op == FileDel {
                    return Ok(if fs.remove(&filename).await? { 1 } else { -1 });
                }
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
                Ok(id as i32)
            }
            FileClose => Ok(if self.open.get_mut(a[0] as usize).and_then(Option::take).is_some() {
                1
            } else {
                -1
            }),
            FileSeek => {
                let Some(file) = self.open.get_mut(a[0] as usize).and_then(Option::as_mut) else {
                    return Ok(-1);
                };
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
            FileWriteInt | FileWriteMedia => {
                let Some(file) = self.open.get_mut(a[0] as usize).and_then(Option::as_mut) else {
                    return Ok(-1);
                };
                if file.read_only {
                    return Ok(-1);
                }
                let ints;
                let data = if op == FileWriteInt {
                    let Some(n) = (a[2] as usize).checked_mul(width) else { return Ok(-1) };
                    ints = int_bytes(vm, a[1], 0, n)?;
                    &ints[..]
                } else {
                    let bytes = vm.media.byte_range(a[1], a[2], a[3] as usize)?;
                    &vm.media.bytes[bytes]
                };
                let count = fs.write(&file.name, file.offset, data).await?;
                file.offset += count;
                Ok(count as i32)
            }
            FileReadInt | FileReadMedia => {
                let Some(file) = self.open.get_mut(a[0] as usize).and_then(Option::as_mut) else {
                    return Ok(-1);
                };
                let (address, offset, size) = if op == FileReadInt {
                    let Some(count) = (a[2] as usize).checked_mul(width) else {
                        return Ok(-1);
                    };
                    cells(vm, a[1], a[2] as usize)?;
                    (a[1], 0, count)
                } else {
                    let dst = vm.media.byte_range(a[1], a[2], a[3] as usize)?;
                    (a[1], dst.start, dst.len())
                };
                let mut buffer: Vec<u8> = vec![0; size];
                let Some(n) = fs.read(&file.name, file.offset, size, &mut buffer).await? else {
                    return Ok(-1);
                };
                if op == FileReadInt {
                    put_int_bytes(vm, address, 0, &buffer[..n])?;
                } else {
                    vm.media.bytes[offset..offset + n].copy_from_slice(&buffer[..n]);
                }
                file.offset += n;
                Ok(n as i32)
            }
        }
    }
}
