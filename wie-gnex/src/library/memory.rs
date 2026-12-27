use alloc::{collections::BTreeMap, format, string::ToString, vec::Vec};
use core::{cmp::Ordering, ops::Range};

use wie_util::{Result, WieError};

use super::Context;
use crate::vm::Vm;

// FreeMemSize is identical across the SDK handset profiles.
const HEAP_BYTES: usize = 0x0f0000;

/// Integer buffers the script allocates with MallocInt, placed after its static cells.
#[derive(Default)]
pub struct Heap {
    start: Option<usize>,
    allocations: BTreeMap<usize, usize>,
}

impl Heap {
    fn free_bytes(&self, vm: &Vm) -> usize {
        let ints = self.allocations.values().sum::<usize>() * 4;
        let media = vm.media.entries.iter().filter(|m| m.variable).map(|m| m.extent.len()).sum::<usize>();
        HEAP_BYTES.saturating_sub(ints + media)
    }

    /// The address of a new zeroed buffer of `size` integers, or 0 when it does not fit.
    pub fn allocate(&mut self, vm: &mut Vm, size: i32) -> i32 {
        if size as usize > self.free_bytes(vm) / 4 {
            return 0;
        }
        if size <= 0 {
            return 0;
        }
        let mut start = *self.start.get_or_insert(vm.cells.len());
        for (&base, &len) in &self.allocations {
            if base - start >= size as usize {
                break;
            }
            start = base + len;
        }
        let Some(end) = start.checked_add(size as usize).filter(|n| *n <= i32::MAX as usize) else {
            return 0;
        };
        if end > vm.cells.len() {
            if vm.cells.try_reserve(end - vm.cells.len()).is_err() {
                return 0;
            }
            vm.cells.resize(end, 0);
        }
        vm.cells[start..end].fill(0);
        self.allocations.insert(start, size as usize);
        start as i32
    }
}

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

/// Stores `data` with a terminator in string media `id`, growing it from the heap when needed.
pub fn set_string(heap: &Heap, vm: &mut Vm, id: i32, data: &[u8]) -> Result<()> {
    // The terminator and word alignment occupy guest memory, including when a string grows implicitly.
    let needed = (data.len() + 1).next_multiple_of(2);
    let dst = if needed > vm.media.body(id)?.len() {
        let free = heap.free_bytes(vm);
        vm.media.resize(id, needed, free)?
    } else {
        let extent = vm.media.entries[id as usize].extent.clone();
        &mut vm.media.bytes[extent]
    };
    dst[..data.len()].copy_from_slice(data);
    dst[data.len()] = 0;
    Ok(())
}

fn word_offset(index: i32) -> Result<i32> {
    index.checked_mul(2).ok_or(WieError::InvalidMemoryAccess(index as u32))
}

pub async fn get_free_memory(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetFreeMemory()");

    Ok(context.library.heap.free_bytes(context.vm) as i32)
}

pub async fn malloc_int(context: &mut Context<'_>, size: i32) -> Result<i32> {
    tracing::debug!("MallocInt({size})");

    Ok(context.library.heap.allocate(context.vm, size))
}

pub async fn free_int(context: &mut Context<'_>, address: i32) -> Result<i32> {
    tracing::debug!("FreeInt({address})");

    let heap = &mut context.library.heap;
    if heap.allocations.remove(&(address as usize)).is_none() {
        return Ok(0);
    }
    let end = heap.allocations.last_key_value().map(|(start, len)| start + len).or(heap.start);
    if let Some(end) = end {
        context.vm.cells.truncate(end);
    }
    Ok(1)
}

pub async fn get_media_size(context: &mut Context<'_>, media: i32) -> Result<i32> {
    tracing::debug!("GetMediaSize({media})");

    Ok(context.vm.media.body(media)?.len() as i32)
}

pub async fn set_media_size(context: &mut Context<'_>, media: i32, size: i32) -> Result<i32> {
    tracing::debug!("SetMediaSize({media}, {size})");

    Ok(i32::from(resize_media(context, media, size).is_some()))
}

/// Resizes media to `size` bytes rounded up to a word, or returns `None` when the size is negative or the heap is full.
fn resize_media<'a>(context: &'a mut Context<'_>, media: i32, size: i32) -> Option<&'a mut [u8]> {
    if size < 0 {
        return None;
    }
    let size = (size as usize).next_multiple_of(2);
    let free = context.library.heap.free_bytes(context.vm);
    context.vm.media.resize(media, size, free).ok()
}

pub async fn str_init(context: &mut Context<'_>, string: i32, length: i32) -> Result<()> {
    tracing::debug!("StrInit({string}, {length})");

    if let Some(buffer) = resize_media(context, string, length) {
        buffer.fill(0);
    }
    Ok(())
}

pub async fn str_len(context: &mut Context<'_>, string: i32) -> Result<i32> {
    tracing::debug!("StrLen({string})");

    Ok(self::string(context.vm, string)?.len() as i32)
}

pub async fn str_cmp(context: &mut Context<'_>, left: i32, right: i32) -> Result<i32> {
    tracing::debug!("StrCmp({left}, {right})");

    Ok(match string(context.vm, left)?.cmp(string(context.vm, right)?) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    })
}

pub async fn str_cpy(context: &mut Context<'_>, destination: i32, source: i32) -> Result<()> {
    tracing::debug!("StrCpy({destination}, {source})");

    let copy = string(context.vm, source)?.to_vec();
    set_string(&context.library.heap, context.vm, destination, &copy)
}

pub async fn str_cat(context: &mut Context<'_>, destination: i32, source: i32) -> Result<()> {
    tracing::debug!("StrCat({destination}, {source})");

    let source = string(context.vm, source)?;
    let mut joined = string(context.vm, destination)?.to_vec();
    joined.extend_from_slice(source);
    set_string(&context.library.heap, context.vm, destination, &joined)
}

pub async fn str_sub(context: &mut Context<'_>, destination: i32, source: i32, start: i32, length: i32) -> Result<()> {
    tracing::debug!("StrSub({destination}, {source}, {start}, {length})");

    let source = string(context.vm, source)?;
    let start = (start as usize).min(source.len());
    let part = source[start..(start.saturating_add(length as usize)).min(source.len())].to_vec();
    set_string(&context.library.heap, context.vm, destination, &part)
}

pub async fn ascii_to_int(context: &mut Context<'_>, string: i32) -> Result<i32> {
    tracing::debug!("AsciiToInt({string})");

    let bytes = self::string(context.vm, string)?.trim_ascii_start();
    let sign = matches!(bytes.first(), Some(b'-' | b'+')) as usize;
    let end = sign + bytes[sign..].iter().take_while(|b| b.is_ascii_digit()).count();
    Ok(core::str::from_utf8(&bytes[..end]).ok().and_then(|s| s.parse().ok()).unwrap_or(0))
}

pub async fn int_to_ascii(context: &mut Context<'_>, string: i32, value: i32) -> Result<()> {
    tracing::debug!("IntToAscii({string}, {value})");

    set_string(&context.library.heap, context.vm, string, value.to_string().as_bytes())
}

pub async fn make_str1(context: &mut Context<'_>, string: i32, format: i32, a: i32) -> Result<()> {
    tracing::debug!("MakeStr1({string}, {format}, {a})");

    make_str(context, string, format, &[a])
}

pub async fn make_str2(context: &mut Context<'_>, string: i32, format: i32, a: i32, b: i32) -> Result<()> {
    tracing::debug!("MakeStr2({string}, {format}, {a}, {b})");

    make_str(context, string, format, &[a, b])
}

pub async fn make_str3(context: &mut Context<'_>, string: i32, format: i32, a: i32, b: i32, c: i32) -> Result<()> {
    tracing::debug!("MakeStr3({string}, {format}, {a}, {b}, {c})");

    make_str(context, string, format, &[a, b, c])
}

pub async fn make_str4(context: &mut Context<'_>, string: i32, format: i32, a: i32, b: i32, c: i32, d: i32) -> Result<()> {
    tracing::debug!("MakeStr4({string}, {format}, {a}, {b}, {c}, {d})");

    make_str(context, string, format, &[a, b, c, d])
}

#[allow(clippy::too_many_arguments)]
pub async fn make_str5(context: &mut Context<'_>, string: i32, format: i32, a: i32, b: i32, c: i32, d: i32, e: i32) -> Result<()> {
    tracing::debug!("MakeStr5({string}, {format}, {a}, {b}, {c}, {d}, {e})");

    make_str(context, string, format, &[a, b, c, d, e])
}

pub async fn make_str_str(context: &mut Context<'_>, string: i32, format: i32, source: i32) -> Result<()> {
    tracing::debug!("MakeStrStr({string}, {format}, {source})");

    make_str(context, string, format, &[source])
}

/// Formats `values` with the printf-style `format` string media into `string`.
fn make_str(context: &mut Context<'_>, string: i32, format: i32, values: &[i32]) -> Result<()> {
    let vm = &*context.vm;
    let fmt = self::string(vm, format)?;
    let mut bytes = fmt.iter().copied().peekable();
    let mut values = values.iter();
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
            Some(b's') => self::string(vm, v)?.to_vec(),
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
    set_string(&context.library.heap, context.vm, string, &out)
}

pub async fn get_char(context: &mut Context<'_>, string: i32, index: i32) -> Result<i32> {
    tracing::debug!("GetChar({string}, {index})");

    let vm = &*context.vm;
    Ok(i32::from(vm.media.bytes[vm.media.byte_range(string, index, 1)?.start]))
}

pub async fn put_char(context: &mut Context<'_>, string: i32, index: i32, value: i32) -> Result<()> {
    tracing::debug!("PutChar({string}, {index}, {value})");

    let index = context.vm.media.byte_range(string, index, 1)?.start;
    context.vm.media.bytes[index] = value as u8;
    Ok(())
}

pub async fn get_byte(context: &mut Context<'_>, address: i32, index: i32) -> Result<i32> {
    tracing::debug!("GetByte({address}, {index})");

    Ok(int_bytes(context.vm, address, index as usize, 1)?[0] as i32)
}

pub async fn put_byte(context: &mut Context<'_>, address: i32, index: i32, value: i32) -> Result<()> {
    tracing::debug!("PutByte({address}, {index}, {value})");

    put_int_bytes(context.vm, address, index as usize, &[value as u8])
}

pub async fn get_bytes(context: &mut Context<'_>, address: i32, index: i32, string: i32, size: i32) -> Result<()> {
    tracing::debug!("GetBytes({address}, {index}, {string}, {size})");

    let bytes = int_bytes(context.vm, address, index as usize, size as usize)?;
    set_string(&context.library.heap, context.vm, string, &bytes)
}

pub async fn put_bytes(context: &mut Context<'_>, address: i32, index: i32, string: i32, size: i32) -> Result<()> {
    tracing::debug!("PutBytes({address}, {index}, {string}, {size})");

    copy_media_to_int(context.vm, address, index, string, 0, size)
}

pub async fn get_word(context: &mut Context<'_>, address: i32, index: i32) -> Result<i32> {
    tracing::debug!("GetWord({address}, {index})");

    let bytes = int_bytes(context.vm, address, word_offset(index)? as usize, 2)?;
    Ok(i32::from(u16::from_le_bytes([bytes[0], bytes[1]])))
}

pub async fn put_word(context: &mut Context<'_>, address: i32, index: i32, value: i32) -> Result<()> {
    tracing::debug!("PutWord({address}, {index}, {value})");

    put_int_bytes(context.vm, address, word_offset(index)? as usize, &(value as u16).to_le_bytes())
}

pub async fn get_word_media(context: &mut Context<'_>, media: i32, index: i32) -> Result<i32> {
    tracing::debug!("GetWordMedia({media}, {index})");

    let area = context.vm.media.byte_range(media, word_offset(index)?, 2)?;
    let bytes = &context.vm.media.bytes[area];
    Ok(i32::from(u16::from_le_bytes([bytes[0], bytes[1]])))
}

pub async fn put_word_media(context: &mut Context<'_>, media: i32, index: i32, value: i32) -> Result<()> {
    tracing::debug!("PutWordMedia({media}, {index}, {value})");

    let area = context.vm.media.byte_range(media, word_offset(index)?, 2)?;
    context.vm.media.bytes[area].copy_from_slice(&(value as u16).to_le_bytes());
    Ok(())
}

pub async fn get_words(context: &mut Context<'_>, address: i32, index: i32, media: i32, words: i32) -> Result<()> {
    tracing::debug!("GetWords({address}, {index}, {media}, {words})");

    let (source_offset, size) = (word_offset(index)?, word_offset(words)? as usize);
    copy_int_to_media(context.vm, media, 0, address, source_offset, size)
}

pub async fn put_words(context: &mut Context<'_>, address: i32, index: i32, media: i32, words: i32) -> Result<()> {
    tracing::debug!("PutWords({address}, {index}, {media}, {words})");

    let (destination_offset, size) = (word_offset(index)?, word_offset(words)?);
    copy_media_to_int(context.vm, address, destination_offset, media, 0, size)
}

pub async fn mem_cpy_int(context: &mut Context<'_>, destination: i32, source: i32, size: i32) -> Result<()> {
    tracing::debug!("MemCpyInt({destination}, {source}, {size})");

    let vm = &mut *context.vm;
    let source = cells(vm, source, size as usize)?;
    let destination = cells(vm, destination, source.len())?;
    vm.cells.copy_within(source, destination.start);
    Ok(())
}

pub async fn mem_cpy_int_to_media(context: &mut Context<'_>, media: i32, index: i32, address: i32, ints: i32) -> Result<()> {
    tracing::debug!("MemCpyIntToMedia({media}, {index}, {address}, {ints})");

    let size = (ints as usize).checked_mul(4).ok_or(WieError::AllocationFailure)?;
    copy_int_to_media(context.vm, media, index, address, 0, size)
}

pub async fn mem_cpy_media_to_int(context: &mut Context<'_>, address: i32, media: i32, index: i32, size: i32) -> Result<()> {
    tracing::debug!("MemCpyMediaToInt({address}, {media}, {index}, {size})");

    copy_media_to_int(context.vm, address, 0, media, index, size)
}

pub async fn mem_cpy_media(
    context: &mut Context<'_>,
    destination: i32,
    destination_index: i32,
    source: i32,
    source_index: i32,
    size: i32,
) -> Result<()> {
    tracing::debug!("MemCpyMedia({destination}, {destination_index}, {source}, {source_index}, {size})");

    copy_media(context.vm, destination, destination_index, source, source_index, size)
}

pub async fn copy_word_int_to_media(context: &mut Context<'_>, media: i32, media_index: i32, address: i32, index: i32, words: i32) -> Result<()> {
    tracing::debug!("CopyWordIntToMedia({media}, {media_index}, {address}, {index}, {words})");

    let (destination_offset, source_offset, size) = (word_offset(media_index)?, word_offset(index)?, word_offset(words)? as usize);
    copy_int_to_media(context.vm, media, destination_offset, address, source_offset, size)
}

pub async fn copy_word_media_to_int(context: &mut Context<'_>, address: i32, index: i32, media: i32, media_index: i32, words: i32) -> Result<()> {
    tracing::debug!("CopyWordMediaToInt({address}, {index}, {media}, {media_index}, {words})");

    let (source_offset, destination_offset, size) = (word_offset(media_index)?, word_offset(index)?, word_offset(words)?);
    copy_media_to_int(context.vm, address, destination_offset, media, source_offset, size)
}

pub async fn copy_word_media_to_media(
    context: &mut Context<'_>,
    destination: i32,
    destination_index: i32,
    source: i32,
    source_index: i32,
    words: i32,
) -> Result<()> {
    tracing::debug!("CopyWordMediaToMedia({destination}, {destination_index}, {source}, {source_index}, {words})");

    let (destination_offset, source_offset, size) = (word_offset(destination_index)?, word_offset(source_index)?, word_offset(words)?);
    copy_media(context.vm, destination, destination_offset, source, source_offset, size)
}

fn copy_media_to_int(vm: &mut Vm, address: i32, offset: i32, media: i32, media_offset: i32, size: i32) -> Result<()> {
    let source = vm.media.byte_range(media, media_offset, size as usize)?;
    let bytes = vm.media.bytes[source].to_vec();
    put_int_bytes(vm, address, offset as usize, &bytes)
}

fn copy_int_to_media(vm: &mut Vm, media: i32, media_offset: i32, address: i32, offset: i32, size: usize) -> Result<()> {
    let destination = vm.media.byte_range(media, media_offset, size)?;
    let bytes = int_bytes(vm, address, offset as usize, size)?;
    vm.media.bytes[destination].copy_from_slice(&bytes);
    Ok(())
}

fn copy_media(vm: &mut Vm, destination: i32, destination_offset: i32, source: i32, source_offset: i32, size: i32) -> Result<()> {
    let source = vm.media.byte_range(source, source_offset, size as usize)?;
    let destination = vm.media.byte_range(destination, destination_offset, source.len())?;
    vm.media.bytes.copy_within(source, destination.start);
    Ok(())
}

pub async fn mem_set_int(context: &mut Context<'_>, address: i32, value: i32, size: i32) -> Result<()> {
    tracing::debug!("MemSetInt({address}, {value}, {size})");

    // The length is in bytes even for an integer buffer (MCC API p. 383).
    let size = size as usize;
    let bounds = cells(context.vm, address, size.div_ceil(4))?;
    for (i, cell) in context.vm.cells[bounds].iter_mut().enumerate() {
        let mut bytes = cell.to_le_bytes();
        bytes[..(size - i * 4).min(4)].fill(value as u8);
        *cell = i32::from_le_bytes(bytes);
    }
    Ok(())
}

pub async fn mem_set_media(context: &mut Context<'_>, media: i32, index: i32, value: i32, size: i32) -> Result<()> {
    tracing::debug!("MemSetMedia({media}, {index}, {value}, {size})");

    let bytes = context.vm.media.byte_range(media, index, size as usize)?;
    context.vm.media.bytes[bytes].fill(value as u8);
    Ok(())
}
