use core::cmp::Ordering;

use bytemuck::{Pod, Zeroable};
use jiff::{Timestamp, tz::Offset};
use wie_backend::System;
use wie_util::{ByteRead, ByteWrite, Result, read_generic, read_null_terminated_string_bytes, write_generic, write_null_terminated_string_bytes};

use crate::{Allocator, ArmCore};

/// R0 already holds the original destination pointer for the ARM ABI return.
pub async fn strcpy(core: &mut ArmCore, _: &mut (), ptr_dst: u32, ptr_src: u32) -> Result<()> {
    tracing::debug!("strcpy({ptr_dst:#x}, {ptr_src:#x})");

    let src = read_null_terminated_string_bytes(core, ptr_src)?;
    write_null_terminated_string_bytes(core, ptr_dst, &src)
}

pub async fn strncpy(core: &mut ArmCore, _: &mut (), ptr_dst: u32, ptr_src: u32, size: u32) -> Result<()> {
    tracing::debug!("strncpy({ptr_dst:#x}, {ptr_src:#x}, {size:#x})");

    for offset in 0..size {
        let byte: u8 = read_generic(core, ptr_src.wrapping_add(offset))?;
        let destination = ptr_dst.wrapping_add(offset);
        if byte == 0 {
            return core.fill_bytes(destination, 0, size - offset);
        }
        write_generic(core, destination, byte)?;
    }

    Ok(())
}

pub async fn strcat(core: &mut ArmCore, _: &mut (), ptr_dst: u32, ptr_src: u32) -> Result<()> {
    tracing::debug!("strcat({ptr_dst:#x}, {ptr_src:#x})");

    let src = read_null_terminated_string_bytes(core, ptr_src)?;
    let dst = read_null_terminated_string_bytes(core, ptr_dst)?;

    let offset = dst.len();
    write_null_terminated_string_bytes(core, ptr_dst + offset as u32, &src)?;

    Ok(())
}

pub async fn strcmp(core: &mut ArmCore, _: &mut (), ptr_str1: u32, ptr_str2: u32) -> Result<u32> {
    tracing::debug!("strcmp({ptr_str1:#x}, {ptr_str2:#x})");

    let str1 = read_null_terminated_string_bytes(core, ptr_str1)?;
    let str2 = read_null_terminated_string_bytes(core, ptr_str2)?;

    Ok(str1.cmp(&str2) as u32)
}

pub async fn strstr(core: &mut ArmCore, _: &mut (), ptr_haystack: u32, ptr_needle: u32) -> Result<u32> {
    tracing::debug!("strstr({ptr_haystack:#x}, {ptr_needle:#x})");

    let haystack = read_null_terminated_string_bytes(core, ptr_haystack)?;
    let needle = read_null_terminated_string_bytes(core, ptr_needle)?;
    let position = if needle.is_empty() {
        Some(0)
    } else {
        haystack.windows(needle.len()).position(|window| window == needle)
    };

    Ok(position.map_or(0, |position| ptr_haystack + position as u32))
}

pub async fn strlen(core: &mut ArmCore, _: &mut (), ptr_str: u32) -> Result<u32> {
    tracing::debug!("strlen({ptr_str:#x})");

    Ok(read_null_terminated_string_bytes(core, ptr_str)?.len() as u32)
}

pub async fn memcpy(core: &mut ArmCore, _: &mut (), ptr_dst: u32, ptr_src: u32, len: u32) -> Result<()> {
    tracing::debug!("memcpy({ptr_dst:#x}, {ptr_src:#x}, {len:#x})");

    let mut buf = [0u8; 4096];
    let mut offset: u32 = 0;
    while offset < len {
        let chunk = ((len - offset) as usize).min(buf.len());
        core.read_bytes(ptr_src.wrapping_add(offset), &mut buf[..chunk])?;
        core.write_bytes(ptr_dst.wrapping_add(offset), &buf[..chunk])?;
        offset = offset.wrapping_add(chunk as u32);
    }
    Ok(())
}

pub async fn memmove(core: &mut ArmCore, _: &mut (), ptr_dst: u32, ptr_src: u32, len: u32) -> Result<u32> {
    tracing::debug!("memmove({ptr_dst:#x}, {ptr_src:#x}, {len:#x})");

    core.copy_bytes(ptr_dst, ptr_src, len)?;
    Ok(ptr_dst)
}

pub async fn memset(core: &mut ArmCore, _: &mut (), ptr_dst: u32, value: u32, len: u32) -> Result<()> {
    tracing::debug!("memset({ptr_dst:#x}, {value:#x}, {len:#x})");

    core.fill_bytes(ptr_dst, value as u8, len)
}

const STRTOK_STATE: u32 = 0x7fff101c; // 4 bytes: strtok continuation pointer.
const COPY_CHUNK: usize = 4096;

pub async fn memcmp(core: &mut ArmCore, _: &mut (), ptr_first: u32, ptr_second: u32, len: u32) -> Result<u32> {
    tracing::debug!("memcmp({ptr_first:#x}, {ptr_second:#x}, {len})");

    let mut first = [0; COPY_CHUNK];
    let mut second = [0; COPY_CHUNK];
    let mut offset = 0;
    while offset < len {
        let chunk = ((len - offset) as usize).min(COPY_CHUNK);
        core.read_bytes(ptr_first.wrapping_add(offset), &mut first[..chunk])?;
        core.read_bytes(ptr_second.wrapping_add(offset), &mut second[..chunk])?;
        let result = first[..chunk].cmp(&second[..chunk]);
        if result != Ordering::Equal {
            return Ok(result as u32);
        }
        offset += chunk as u32;
    }
    Ok(0)
}

pub async fn memchr(core: &mut ArmCore, _: &mut (), ptr: u32, value: u32, len: u32) -> Result<u32> {
    tracing::debug!("memchr({ptr:#x}, {value:#x}, {len})");

    let mut buf = [0; COPY_CHUNK];
    let mut offset = 0;
    while offset < len {
        let chunk = ((len - offset) as usize).min(COPY_CHUNK);
        core.read_bytes(ptr.wrapping_add(offset), &mut buf[..chunk])?;
        if let Some(index) = buf[..chunk].iter().position(|byte| *byte == value as u8) {
            return Ok(ptr.wrapping_add(offset).wrapping_add(index as u32));
        }
        offset += chunk as u32;
    }
    Ok(0)
}

pub async fn strncat(core: &mut ArmCore, _: &mut (), ptr_dst: u32, ptr_src: u32, size: u32) -> Result<u32> {
    tracing::debug!("strncat({ptr_dst:#x}, {ptr_src:#x}, {size:#x})");

    let dst_len = read_null_terminated_string_bytes(core, ptr_dst)?.len() as u32;
    let mut copied = 0;
    while copied < size {
        let byte: u8 = read_generic(core, ptr_src.wrapping_add(copied))?;
        if byte == 0 {
            break;
        }
        write_generic(core, ptr_dst.wrapping_add(dst_len).wrapping_add(copied), byte)?;
        copied += 1;
    }
    write_generic(core, ptr_dst.wrapping_add(dst_len).wrapping_add(copied), 0u8)?;

    Ok(ptr_dst)
}

pub async fn strncmp(core: &mut ArmCore, _: &mut (), ptr_str1: u32, ptr_str2: u32, size: u32) -> Result<u32> {
    tracing::debug!("strncmp({ptr_str1:#x}, {ptr_str2:#x}, {size:#x})");

    for offset in 0..size {
        let first: u8 = read_generic(core, ptr_str1.wrapping_add(offset))?;
        let second: u8 = read_generic(core, ptr_str2.wrapping_add(offset))?;
        if first != second || first == 0 {
            return Ok((i32::from(first) - i32::from(second)) as u32);
        }
    }

    Ok(0)
}

pub async fn strchr(core: &mut ArmCore, _: &mut (), mut ptr_str: u32, character: u32) -> Result<u32> {
    tracing::debug!("strchr({ptr_str:#x}, {character:#x})");

    loop {
        let byte: u8 = read_generic(core, ptr_str)?;
        if byte == character as u8 {
            return Ok(ptr_str);
        }
        if byte == 0 {
            return Ok(0);
        }
        ptr_str = ptr_str.wrapping_add(1);
    }
}

pub async fn strtok(core: &mut ArmCore, _: &mut (), ptr_str: u32, ptr_delimiters: u32) -> Result<u32> {
    tracing::debug!("strtok({ptr_str:#x}, {ptr_delimiters:#x})");

    let mut cursor = if ptr_str == 0 { read_generic(core, STRTOK_STATE)? } else { ptr_str };
    let delimiters = read_null_terminated_string_bytes(core, ptr_delimiters)?;
    let mut token = 0;
    while cursor != 0 {
        let byte: u8 = read_generic(core, cursor)?;
        if byte == 0 {
            cursor = 0;
            break;
        }
        if delimiters.contains(&byte) {
            if token != 0 {
                write_generic(core, cursor, 0u8)?;
                cursor = cursor.wrapping_add(1);
                break;
            }
        } else if token == 0 {
            token = cursor;
        }
        cursor = cursor.wrapping_add(1);
    }
    write_generic(core, STRTOK_STATE, cursor)?;
    Ok(token)
}

pub async fn atoi(core: &mut ArmCore, _: &mut (), ptr_str: u32) -> Result<u32> {
    tracing::debug!("atoi({ptr_str:#x})");

    let bytes = read_null_terminated_string_bytes(core, ptr_str)?;
    let (value, _) = parse_signed_integer(&bytes, 10);
    Ok(value)
}

pub async fn atol(core: &mut ArmCore, _: &mut (), ptr_str: u32) -> Result<u32> {
    tracing::debug!("atol({ptr_str:#x})");

    // long is 32 bits on this target, so atol parses the same range as atoi.
    let bytes = read_null_terminated_string_bytes(core, ptr_str)?;
    let (value, _) = parse_signed_integer(&bytes, 10);
    Ok(value)
}

pub async fn strtol(core: &mut ArmCore, _: &mut (), ptr_str: u32, ptr_end: u32, base: u32) -> Result<u32> {
    tracing::debug!("strtol({ptr_str:#x}, {ptr_end:#x}, {base})");

    if ptr_end != 0 {
        write_generic(core, ptr_end, ptr_str)?;
    }
    // shortcut: errno has no identified guest ABI; report EINVAL/ERANGE once that ABI is known.
    if base != 0 && !(2..=36).contains(&base) {
        return Ok(0);
    }
    let bytes = read_null_terminated_string_bytes(core, ptr_str)?;
    let (value, consumed) = parse_signed_integer(&bytes, base);
    if ptr_end != 0 && consumed != 0 {
        write_generic(core, ptr_end, ptr_str.wrapping_add(consumed as u32))?;
    }
    Ok(value)
}

fn parse_signed_integer(bytes: &[u8], mut base: u32) -> (u32, usize) {
    let mut offset = 0;
    while matches!(bytes.get(offset), Some(b' ' | b'\t'..=b'\r')) {
        offset += 1;
    }
    let negative = bytes.get(offset) == Some(&b'-');
    if matches!(bytes.get(offset), Some(b'+' | b'-')) {
        offset += 1;
    }
    if (base == 0 || base == 16)
        && bytes.get(offset) == Some(&b'0')
        && matches!(bytes.get(offset + 1), Some(b'x' | b'X'))
        && bytes.get(offset + 2).is_some_and(u8::is_ascii_hexdigit)
    {
        base = 16;
        offset += 2;
    } else if base == 0 {
        base = if bytes.get(offset) == Some(&b'0') { 8 } else { 10 };
    }

    let start = offset;
    let limit = if negative { 0x8000_0000 } else { 0x7fff_ffff };
    let mut value = 0u32;
    while let Some(&byte) = bytes.get(offset) {
        let Some(digit) = char::from(byte).to_digit(base) else {
            break;
        };
        value = value.saturating_mul(base).saturating_add(digit).min(limit);
        offset += 1;
    }
    let consumed = if offset == start { 0 } else { offset };
    (if negative { value.wrapping_neg() } else { value }, consumed)
}

pub async fn time(core: &mut ArmCore, system: &mut System, ptr_time: u32) -> Result<u32> {
    let epoch_seconds = (system.platform().now().raw() / 1000) as u32;
    tracing::debug!("time({ptr_time:#x}) -> {epoch_seconds}");

    if ptr_time != 0 {
        write_generic(core, ptr_time, epoch_seconds)?;
    }

    Ok(epoch_seconds)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: i32,
    tm_zone: u32,
}

pub async fn localtime(core: &mut ArmCore, _: &mut (), ptr_time: u32) -> Result<u32> {
    tracing::debug!("localtime({ptr_time:#x})");

    let result = Allocator::alloc(core, size_of::<Tm>() as u32)?;
    let time: u32 = read_generic(core, ptr_time)?;
    let kst = Offset::constant(9);
    let dt = kst.to_datetime(Timestamp::from_second(time.into()).unwrap());
    write_generic(
        core,
        result,
        Tm {
            tm_sec: dt.second().into(),
            tm_min: dt.minute().into(),
            tm_hour: dt.hour().into(),
            tm_mday: dt.day().into(),
            tm_mon: i32::from(dt.month()) - 1,
            tm_year: i32::from(dt.year()) - 1900,
            tm_wday: dt.weekday().to_sunday_zero_offset().into(),
            tm_yday: dt.day_of_year().into(),
            tm_isdst: 0,
            tm_gmtoff: kst.seconds(),
            tm_zone: 0,
        },
    )?;
    Ok(result)
}
