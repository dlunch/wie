use alloc::{format, string::ToString, vec::Vec};
use core::{cmp::Ordering, ops::Range};

use wie_util::{Result, WieError};

use super::abi::MemoryFn;
use super::{HEAP_BYTES, Library};
use crate::vm::Vm;

pub fn range(start: i32, length: usize, limit: usize) -> Result<Range<usize>> {
    let address = start as usize;
    let end = address
        .checked_add(length)
        .filter(|&end| end <= limit)
        .ok_or(WieError::InvalidMemoryAccess(start as u32))?;
    Ok(address..end)
}

pub fn cells(vm: &Vm, address: i32, length: usize) -> Result<Range<usize>> {
    if address == 0 && length != 0 {
        return Err(WieError::InvalidMemoryAccess(0));
    }
    let start = if vm.gnex { address } else { i32::from(address as u16) };
    range(start, length, vm.cells.len())
}

pub fn string(vm: &Vm, id: i32) -> Result<&[u8]> {
    let data = vm.media.body(id)?;
    Ok(&data[..data.iter().position(|&b| b == 0).unwrap_or(data.len())])
}

pub fn int_bytes(vm: &Vm, address: i32, offset: usize, size: usize) -> Result<Vec<u8>> {
    let width = if vm.gnex { 4 } else { 2 };
    let end = offset.checked_add(size).ok_or(WieError::InvalidMemoryAccess(address as u32))?;
    let cells = &vm.cells[cells(vm, address, end.div_ceil(width))?];
    Ok((offset..end).map(|i| cells[i / width].to_le_bytes()[i % width]).collect())
}

pub fn put_int_bytes(vm: &mut Vm, address: i32, offset: usize, data: &[u8]) -> Result<()> {
    let width = if vm.gnex { 4 } else { 2 };
    let end = offset.checked_add(data.len()).ok_or(WieError::InvalidMemoryAccess(address as u32))?;
    let bounds = cells(vm, address, end.div_ceil(width))?;
    let cells = &mut vm.cells[bounds];
    for (i, &byte) in (offset..end).zip(data) {
        let cell = &mut cells[i / width];
        let mut bytes = cell.to_le_bytes();
        bytes[i % width] = byte;
        *cell = if vm.gnex {
            i32::from_le_bytes(bytes)
        } else {
            i16::from_le_bytes([bytes[0], bytes[1]]) as i32
        };
    }
    Ok(())
}

impl Library {
    pub fn free_bytes(&self, vm: &Vm) -> usize {
        let ints = self.allocations.values().sum::<usize>() * 4;
        let media = vm.media.entries.iter().filter(|m| m.variable).map(|m| m.extent.len()).sum::<usize>();
        HEAP_BYTES.saturating_sub(ints + media)
    }

    pub fn set_string(&self, vm: &mut Vm, id: i32, data: &[u8]) -> Result<()> {
        // The terminator and word alignment occupy guest memory, including when a string grows implicitly.
        let needed = (data.len() + 1).next_multiple_of(2);
        let dst = if needed > vm.media.body(id)?.len() {
            let free = self.free_bytes(vm);
            vm.media.resize(id, needed, free)?
        } else {
            let extent = vm.media.entries[id as usize].extent.clone();
            &mut vm.media.bytes[extent]
        };
        dst[..data.len()].copy_from_slice(data);
        dst[data.len()] = 0;
        Ok(())
    }

    pub fn memory(&self, op: MemoryFn, a: &[i32], vm: &mut Vm) -> Result<i32> {
        use MemoryFn::*;

        let id = a[0];
        let word_offset = |index: i32| index.checked_mul(2).ok_or(WieError::InvalidMemoryAccess(index as u32));
        match op {
            StrLen => return Ok(string(vm, id)?.len() as i32),
            StrCmp => {
                return Ok(match string(vm, id)?.cmp(string(vm, a[1])?) {
                    Ordering::Less => -1,
                    Ordering::Equal => 0,
                    Ordering::Greater => 1,
                });
            }
            AsciiToInt => {
                let bytes = string(vm, id)?.trim_ascii_start();
                let sign = matches!(bytes.first(), Some(b'-' | b'+')) as usize;
                let end = sign + bytes[sign..].iter().take_while(|b| b.is_ascii_digit()).count();
                return Ok(core::str::from_utf8(&bytes[..end]).ok().and_then(|s| s.parse().ok()).unwrap_or(0));
            }
            IntToAscii => self.set_string(vm, id, a[1].to_string().as_bytes())?,
            StrCpy | StrSub | StrCat => {
                let src = string(vm, a[1])?;
                let mut out = Vec::new();
                if op == StrCat {
                    out.extend_from_slice(string(vm, id)?);
                }
                if op == StrSub {
                    let start = (a[2] as usize).min(src.len());
                    out.extend_from_slice(&src[start..(start.saturating_add(a[3] as usize)).min(src.len())]);
                } else {
                    out.extend_from_slice(src);
                }
                self.set_string(vm, id, &out)?;
            }
            SetMediaSize | StrInit => {
                if a[1] < 0 {
                    return Ok(0);
                }
                let size = (a[1] as usize).next_multiple_of(2);
                let free = self.free_bytes(vm);
                let Ok(buf) = vm.media.resize(id, size, free) else {
                    return Ok(0);
                };
                if op == StrInit {
                    buf.fill(0);
                }
                return Ok(1);
            }
            GetMediaSize => return Ok(vm.media.body(id)?.len() as i32),
            GetChar => return Ok(i32::from(vm.media.bytes[vm.media.byte_range(id, a[1], 1)?.start])),
            PutChar => {
                let index = vm.media.byte_range(id, a[1], 1)?.start;
                vm.media.bytes[index] = a[2] as u8;
            }
            GetWord => {
                let bytes = int_bytes(vm, id, word_offset(a[1])? as usize, 2)?;
                return Ok(i32::from(u16::from_le_bytes([bytes[0], bytes[1]])));
            }
            PutWord => put_int_bytes(vm, id, word_offset(a[1])? as usize, &(a[2] as u16).to_le_bytes())?,
            GetWordMedia | PutWordMedia => {
                let area = vm.media.byte_range(id, word_offset(a[1])?, 2)?;
                let bytes = &mut vm.media.bytes[area];
                if op == GetWordMedia {
                    return Ok(i32::from(u16::from_le_bytes([bytes[0], bytes[1]])));
                }
                bytes.copy_from_slice(&(a[2] as u16).to_le_bytes());
            }
            GetByte => return Ok(int_bytes(vm, id, a[1] as usize, 1)?[0] as i32),
            PutByte => put_int_bytes(vm, id, a[1] as usize, &[a[2] as u8])?,
            GetBytes => {
                let bytes = int_bytes(vm, id, a[1] as usize, a[3] as usize)?;
                self.set_string(vm, a[2], &bytes)?;
            }
            PutBytes | PutWords | MemCpyMediaToInt | CopyWordMediaToInt => {
                let (src, src_offset, dst_offset, size) = match op {
                    PutBytes => (a[2], 0, a[1], a[3]),
                    PutWords => (a[2], 0, word_offset(a[1])?, word_offset(a[3])?),
                    MemCpyMediaToInt => (a[1], a[2], 0, a[3]),
                    _ => (a[2], word_offset(a[3])?, word_offset(a[1])?, word_offset(a[4])?),
                };
                let src = vm.media.byte_range(src, src_offset, size as usize)?;
                let bytes = vm.media.bytes[src].to_vec();
                put_int_bytes(vm, id, dst_offset as usize, &bytes)?;
            }
            MemCpyInt => {
                let src = cells(vm, a[1], a[2] as usize)?;
                let dst = cells(vm, id, src.len())?;
                vm.cells.copy_within(src, dst.start);
            }
            MemSetMedia => {
                let bytes = vm.media.byte_range(id, a[1], a[3] as usize)?;
                vm.media.bytes[bytes].fill(a[2] as u8);
            }
            MemSetInt => {
                // The length is in bytes even for an integer buffer (MCC API p. 383).
                let size = a[2] as usize;
                let bounds = cells(vm, id, size.div_ceil(4))?;
                for (i, cell) in vm.cells[bounds].iter_mut().enumerate() {
                    let mut bytes = cell.to_le_bytes();
                    bytes[..(size - i * 4).min(4)].fill(a[1] as u8);
                    *cell = i32::from_le_bytes(bytes);
                }
            }
            GetWords | MemCpyIntToMedia | CopyWordIntToMedia => {
                let (dst, dst_offset, src, src_offset, size) = match op {
                    GetWords => (a[2], 0, id, word_offset(a[1])?, word_offset(a[3])? as usize),
                    MemCpyIntToMedia => (id, a[1], a[2], 0, (a[3] as usize).checked_mul(4).ok_or(WieError::AllocationFailure)?),
                    _ => (id, word_offset(a[1])?, a[2], word_offset(a[3])?, word_offset(a[4])? as usize),
                };
                let dst = vm.media.byte_range(dst, dst_offset, size)?;
                let bytes = int_bytes(vm, src, src_offset as usize, size)?;
                vm.media.bytes[dst].copy_from_slice(&bytes);
            }
            MemCpyMedia | CopyWordMediaToMedia => {
                let (dst_offset, src_offset, size) = if op == CopyWordMediaToMedia {
                    (word_offset(a[1])?, word_offset(a[3])?, word_offset(a[4])?)
                } else {
                    (a[1], a[3], a[4])
                };
                let src = vm.media.byte_range(a[2], src_offset, size as usize)?;
                let dst = vm.media.byte_range(id, dst_offset, src.len())?;
                vm.media.bytes.copy_within(src, dst.start);
            }
            MakeStr1 | MakeStr2 | MakeStr3 | MakeStr4 | MakeStr5 | MakeStrStr => {
                let fmt = string(vm, a[1])?;
                let mut bytes = fmt.iter().copied().peekable();
                let mut values = a[2..].iter();
                let mut out = Vec::new();
                while let Some(ch) = bytes.next() {
                    if ch != b'%' {
                        out.push(ch);
                        continue;
                    }
                    if bytes.next_if_eq(&b'%').is_some() {
                        out.push(b'%');
                        continue;
                    }
                    let zeroes = bytes.next_if_eq(&b'0').is_some();
                    let mut width = 0usize;
                    while let Some(d) = bytes.next_if(u8::is_ascii_digit) {
                        width = width
                            .checked_mul(10)
                            .and_then(|w| w.checked_add((d - b'0') as usize))
                            .ok_or(WieError::AllocationFailure)?;
                    }
                    let Some(&v) = values.next() else {
                        return Err(WieError::FatalError("Missing format argument".into()));
                    };
                    let unsigned = if vm.gnex { v as u32 } else { u32::from(v as u16) };
                    let value = match bytes.next() {
                        Some(b'd' | b'i') => v.to_string().into_bytes(),
                        Some(b'x') => format!("{unsigned:x}").into_bytes(),
                        Some(b'X') => format!("{unsigned:X}").into_bytes(),
                        Some(b'u') => unsigned.to_string().into_bytes(),
                        Some(b'c') => alloc::vec![v as u8],
                        Some(b's') => string(vm, v)?.to_vec(),
                        other => return Err(WieError::Unimplemented(format!("SGS string format {other:?}"))),
                    };
                    let padding = width.saturating_sub(value.len());
                    if out.len().saturating_add(width.max(value.len())) > HEAP_BYTES {
                        return Err(WieError::AllocationFailure);
                    }
                    out.try_reserve(padding.checked_add(value.len()).ok_or(WieError::AllocationFailure)?)
                        .map_err(|_| WieError::AllocationFailure)?;
                    if zeroes && padding > 0 && value.starts_with(b"-") {
                        out.push(b'-');
                        out.resize(out.len() + padding, b'0');
                        out.extend_from_slice(&value[1..]);
                    } else {
                        out.resize(out.len() + padding, if zeroes { b'0' } else { b' ' });
                        out.extend(value);
                    }
                }
                self.set_string(vm, id, &out)?;
            }
        }
        Ok(0)
    }
}
