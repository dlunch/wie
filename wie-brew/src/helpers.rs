use alloc::{string::String, vec::Vec};
use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable};
use encoding_rs::EUC_KR;
use jiff::{Timestamp, tz::Offset};

use wie_backend::System;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{
    ByteWrite, Result, WieError, format_guest, read_generic, read_null_terminated_string_bytes, sprintf, write_generic,
    write_null_terminated_string_bytes,
};

use crate::{Context, Method, display, shell::Shell};

const GAV_LATIN1: u32 = 1;

pub const METHODS: &[Method] = methods![
    memmove,
    memset,
    strcpy,
    strcat,
    strcmp,
    strlen,
    strchr,
    strrchr,
    aee_sprintf,
    wstrcpy,
    wstrcat,
    wstrcmp,
    wstrlen,
    wstrchr,
    wstrrchr,
    wsprintf,
    strtowstr,
    wstrtostr,
    wstrtofloat,
    floattowstr,
    utf8towstr,
    wstrtoutf8,
    wstrlower,
    wstrupper,
    chartype,
    setup_native_image,
    aee_malloc,
    aee_free,
    wstrdup,
    realloc,
    wwritelongex,
    wstrsize,
    wstrncopyn,
    oemstr_len,
    oemstr_size,
    get_aee_version,
    atoi,
    f_op,
    f_cmp,
    dbgprintf,
    wstrcompress,
    local_time_offset,
    get_rand,
    get_time_ms,
    get_up_time_ms,
    get_time_seconds,
    get_julian_date,
    sysfree,
    get_app_instance,
    strtoul,
    strncpy,
    strncmp,
    stricmp,
    strnicmp,
    strstr,
    memcmp,
    memchr,
    strexpand,
    stristr,
    memstr,
    wstrncmp,
    strdup,
    strbegins,
    strends,
    strchrend,
    strchrsend,
    memrchr,
    memchrend,
    memrchrbegin,
    strlower,
    strupper,
    wstricmp,
    wstrnicmp,
    inet_aton,
    inet_ntoa,
    swapl,
    swaps,
    get_fs_free,
    get_ram_free,
];

// The SDK's device MALLOC clears the allocation. Its size travels with it for FREE.
pub fn malloc(core: &mut ArmCore, shell: u32, size: u32) -> Result<u32> {
    let Some(total) = size.checked_add(size_of::<u32>() as u32) else {
        return Ok(0);
    };
    let base = match Allocator::alloc_list(core, total) {
        Err(WieError::AllocationFailure) => return Ok(0),
        result => result?,
    };
    write_generic(core, base, total)?;
    let ptr = base + size_of::<u32>() as u32;
    core.fill_bytes(ptr, 0, size)?;
    let counter = shell + offset_of!(Shell, allocated_bytes) as u32;
    let used: u32 = read_generic(core, counter)?;
    write_generic(core, counter, used + size)?;
    Ok(ptr)
}

pub fn free(core: &mut ArmCore, shell: u32, ptr: u32) -> Result<()> {
    if ptr == 0 {
        return Ok(());
    }
    let base = ptr.checked_sub(size_of::<u32>() as u32).ok_or(WieError::InvalidMemoryAccess(ptr))?;
    let total: u32 = read_generic(core, base)?;
    let counter = shell + offset_of!(Shell, allocated_bytes) as u32;
    let used: u32 = read_generic(core, counter)?;
    let size = total.checked_sub(size_of::<u32>() as u32).ok_or(WieError::InvalidMemoryAccess(ptr))?;
    let remaining = used.checked_sub(size).ok_or(WieError::InvalidMemoryAccess(ptr))?;
    Allocator::free(core, base, total)?;
    write_generic(core, counter, remaining)
}

pub fn wide_length(core: &ArmCore, ptr: u32) -> Result<u32> {
    let mut length = 0;
    while read_generic::<u16, _>(core, ptr.wrapping_add(length * 2))? != 0 {
        length += 1;
    }
    Ok(length)
}

// KTF represents an ASCII character in the low byte, and a KSC5601 character
// as its two original bytes in guest memory.
pub fn decode_wide(units: &[u16]) -> String {
    let mut bytes = Vec::with_capacity(units.len() * 2);
    for unit in units {
        let [lo, hi] = unit.to_le_bytes();
        bytes.push(lo);
        if hi != 0 {
            bytes.push(hi);
        }
    }
    EUC_KR.decode_without_bom_handling(&bytes).0.into_owned()
}

fn expanded_units(bytes: &[u8]) -> impl Iterator<Item = u16> + '_ {
    let mut bytes = bytes.iter().copied();
    core::iter::from_fn(move || {
        let lo = bytes.next()?;
        let hi = if lo.is_ascii() { 0 } else { bytes.next()? };
        Some(u16::from_le_bytes([lo, hi]))
    })
}

pub fn encode_wide(text: &str) -> Vec<u16> {
    expanded_units(&EUC_KR.encode(text).0).collect()
}

pub fn wide_string(core: &ArmCore, address: u32) -> Result<String> {
    let mut units = Vec::new();
    loop {
        let unit = read_generic(core, address + 2 * units.len() as u32)?;
        if unit == 0 {
            return Ok(decode_wide(&units));
        }
        units.push(unit);
    }
}

fn write_wide(core: &mut ArmCore, ptr: u32, capacity: u32, units: impl Iterator<Item = u16>) -> Result<()> {
    if (capacity as i32) < 2 {
        return Ok(());
    }
    let mut cursor = ptr;
    for unit in units.take((capacity / 2 - 1) as usize) {
        write_generic(core, cursor, unit)?;
        cursor += 2;
    }
    write_generic(core, cursor, 0u16)
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct JulianDate {
    year: u16,
    month: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    weekday: u16,
}

fn compare_bytes(core: &ArmCore, first: u32, second: u32, limit: u32, stop_at_nul: bool, ignore_case: bool) -> Result<u32> {
    for offset in 0..limit {
        let mut lhs: u8 = read_generic(core, first.wrapping_add(offset))?;
        let mut rhs: u8 = read_generic(core, second.wrapping_add(offset))?;
        if ignore_case {
            lhs = lhs.to_ascii_lowercase();
            rhs = rhs.to_ascii_lowercase();
        }
        if lhs != rhs || (stop_at_nul && lhs == 0) {
            return Ok((i32::from(lhs) - i32::from(rhs)) as u32);
        }
    }
    Ok(0)
}

fn ascii_case(core: &mut ArmCore, mut ptr: u32, case: fn(&u8) -> u8) -> Result<()> {
    loop {
        let unit: u16 = read_generic(core, ptr)?;
        if unit == 0 {
            return Ok(());
        }
        if unit <= 0x7f {
            write_generic(core, ptr, u16::from(case(&(unit as u8))))?;
        }
        ptr += 2;
    }
}

fn local_time_ms(system: &System) -> u32 {
    // Korean handset local time is UTC+9 year-round.
    ((system.platform().now().raw() + 9 * 3_600_000) % 86_400_000) as u32
}

async fn memmove(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32, len: u32) -> Result<u32> {
    tracing::debug!("memmove({dst:#x}, {src:#x}, {len:#x})");
    core.copy_bytes(dst, src, len)?;
    Ok(dst)
}

async fn memset(core: &mut ArmCore, _: &mut Context, dst: u32, value: u32, len: u32) -> Result<u32> {
    tracing::debug!("memset({dst:#x}, {value:#x}, {len:#x})");
    core.fill_bytes(dst, value as u8, len)?;
    Ok(dst)
}

async fn strcpy(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32) -> Result<u32> {
    tracing::debug!("strcpy({dst:#x}, {src:#x})");
    let value = read_null_terminated_string_bytes(core, src)?;
    write_null_terminated_string_bytes(core, dst, &value)?;
    Ok(dst)
}

async fn strcat(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32) -> Result<u32> {
    tracing::debug!("strcat({dst:#x}, {src:#x})");
    let value = read_null_terminated_string_bytes(core, src)?;
    let offset = read_null_terminated_string_bytes(core, dst)?.len() as u32;
    write_null_terminated_string_bytes(core, dst + offset, &value)?;
    Ok(dst)
}

async fn strcmp(core: &mut ArmCore, _: &mut Context, first: u32, second: u32) -> Result<u32> {
    tracing::debug!("strcmp({first:#x}, {second:#x})");
    compare_bytes(core, first, second, u32::MAX, true, false)
}

async fn strlen(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("strlen({src:#x})");
    Ok(read_null_terminated_string_bytes(core, src)?.len() as u32)
}

stub!(strchr, "strchr", (src, ch), 0);

stub!(strrchr, "strrchr", (src, ch), 0);

async fn aee_sprintf(core: &mut ArmCore, _: &mut Context, dst: u32, format: u32) -> Result<u32> {
    tracing::debug!("sprintf({dst:#x}, {format:#x})");
    let fmt = read_null_terminated_string_bytes(core, format)?;
    // AEEStdLib.h specifies that SPRINTF returns zero without writing if the format contains %f.
    if fmt.windows(2).any(|part| part == b"%f") {
        return Ok(0);
    }
    let text = sprintf(core, &fmt, (2..).map(|i| core.read_param(i)))?;
    write_null_terminated_string_bytes(core, dst, &text)?;
    Ok(text.len() as u32)
}

async fn wstrcpy(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32) -> Result<u32> {
    tracing::debug!("wstrcpy({dst:#x}, {src:#x})");
    let length = wide_length(core, src)?;
    core.copy_bytes(dst, src, (length + 1) * 2)?;
    Ok(dst)
}

async fn wstrcat(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32) -> Result<u32> {
    tracing::debug!("wstrcat({dst:#x}, {src:#x})");
    let length = wide_length(core, src)?;
    let offset = wide_length(core, dst)? * 2;
    core.copy_bytes(dst + offset, src, (length + 1) * 2)?;
    Ok(dst)
}

stub!(wstrcmp, "wstrcmp", (first, second), 0);

async fn wstrlen(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("wstrlen({src:#x})");
    wide_length(core, src)
}

stub!(wstrchr, "wstrchr", (src, ch), 0);

stub!(wstrrchr, "wstrrchr", (src, ch), 0);

async fn wsprintf(core: &mut ArmCore, _: &mut Context, dst: u32, capacity: u32, format: u32) -> Result<()> {
    tracing::debug!("wsprintf({dst:#x}, {capacity:#x}, {format:#x})");
    let format = wide_string(core, format)?;
    let text = if format.contains("%f") {
        String::new()
    } else {
        format_guest(&format, (3..).map(|i| core.read_param(i)), &mut |ptr, _| wide_string(core, ptr))?
    };
    write_wide(core, dst, capacity, encode_wide(&text).into_iter())?;
    Ok(())
}

async fn strtowstr(core: &mut ArmCore, _: &mut Context, src: u32, dst: u32, capacity: u32) -> Result<u32> {
    tracing::debug!("strtowstr({src:#x}, {dst:#x}, {capacity:#x})");
    if (capacity as i32) > 0 {
        let bytes = read_null_terminated_string_bytes(core, src)?;
        write_wide(core, dst, capacity, expanded_units(&bytes))?;
    }
    Ok(dst)
}

async fn wstrtostr(core: &mut ArmCore, _: &mut Context, src: u32, dst: u32, capacity: u32) -> Result<u32> {
    tracing::debug!("wstrtostr({src:#x}, {dst:#x}, {capacity:#x})");
    if (capacity as i32) <= 0 {
        return Ok(dst);
    }
    let mut offset = 0;
    let mut cursor = src;
    loop {
        let unit: u16 = read_generic(core, cursor)?;
        if unit == 0 {
            break;
        }
        let bytes = unit.to_le_bytes();
        let width = if bytes[1] == 0 { 1 } else { 2 };
        if offset + width >= capacity {
            break;
        }
        core.write_bytes(dst + offset, &bytes[..width as usize])?;
        cursor += 2;
        offset += width;
    }
    write_generic(core, dst + offset, 0u8)?;
    Ok(dst)
}

stub!(wstrtofloat, "wstrtofloat", (src), f64, 0.0);

stub!(floattowstr, "floattowstr", (value_low, value_high, dst, capacity), 0);

stub!(utf8towstr, "utf8towstr", (src, len, dst, capacity), 0);

stub!(wstrtoutf8, "wstrtoutf8", (src, len, dst, capacity), 0);

async fn wstrlower(core: &mut ArmCore, _: &mut Context, dst: u32) -> Result<()> {
    tracing::debug!("wstrlower({dst:#x})");
    ascii_case(core, dst, u8::to_ascii_lowercase)
}

async fn wstrupper(core: &mut ArmCore, _: &mut Context, dst: u32) -> Result<()> {
    tracing::debug!("wstrupper({dst:#x})");
    ascii_case(core, dst, u8::to_ascii_uppercase)
}

stub!(chartype, "chartype", (ch), 0);

async fn setup_native_image(core: &mut ArmCore, ctx: &mut Context, class_id: u32, src: u32, info: u32, realloc: u32) -> Result<u32> {
    tracing::debug!("SetupNativeImage({class_id:#x}, {src:#x}, {info:#x}, {realloc:#x})");
    display::convert_bmp(core, ctx.shell, class_id, src, info, realloc)
}

async fn aee_malloc(core: &mut ArmCore, ctx: &mut Context, size: u32) -> Result<u32> {
    tracing::debug!("malloc({size:#x})");
    malloc(core, ctx.shell, size)
}

async fn aee_free(core: &mut ArmCore, ctx: &mut Context, ptr: u32) -> Result<()> {
    tracing::debug!("free({ptr:#x})");
    free(core, ctx.shell, ptr)
}

stub!(wstrdup, "wstrdup", (src), 0);

stub!(realloc, "realloc", (src, size), 0);

stub!(wwritelongex, "wwritelongex", (dst, value, pad, remaining), 0);

async fn wstrsize(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("wstrsize({src:#x})");
    let length = wide_length(core, src)?;
    Ok(if length == 0 { 0 } else { (length + 1) * 2 })
}

async fn wstrncopyn(core: &mut ArmCore, _: &mut Context, dst: u32, capacity: u32, src: u32, count: u32) -> Result<u32> {
    tracing::debug!("wstrncopyn({dst:#x}, {capacity:#x}, {src:#x}, {count:#x})");
    if (capacity as i32) > 0 {
        let mut i = 0;
        while i < capacity - 1 && i < count {
            let ch: u16 = read_generic(core, src + 2 * i)?;
            if ch == 0 {
                break;
            }
            write_generic(core, dst + 2 * i, ch)?;
            i += 1;
        }
        write_generic(core, dst + 2 * i, 0u16)?;
    }
    Ok(dst)
}

stub!(oemstr_len, "OEMStrLen", (src), 0);

stub!(oemstr_size, "OEMStrSize", (src), 0);

async fn get_aee_version(core: &mut ArmCore, _: &mut Context, dst: u32, capacity: u32, flags: u32) -> Result<u32> {
    tracing::debug!("GetAEEVersion({dst:#x}, {capacity:#x}, {flags:#x})");
    let version = "1.1.0.0";
    if dst != 0 && (capacity as i32) > 0 {
        if flags & GAV_LATIN1 != 0 {
            let len = version.len().min(capacity as usize - 1);
            write_null_terminated_string_bytes(core, dst, &version.as_bytes()[..len])?;
        } else {
            write_wide(core, dst, capacity, version.encode_utf16())?;
        }
    }
    Ok(0x0101_0000)
}

async fn atoi(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("atoi({src:#x})");
    let bytes = read_null_terminated_string_bytes(core, src)?;
    let trimmed = bytes.trim_ascii_start();
    let (digits, negative) = match trimmed.split_first() {
        Some((b'-', rest)) => (rest, true),
        Some((b'+', rest)) => (rest, false),
        _ => (trimmed, false),
    };
    let value = digits
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .fold(0u32, |n, &b| n.wrapping_mul(10).wrapping_add((b - b'0') as u32));
    Ok(if negative { value.wrapping_neg() } else { value })
}

stub!(f_op, "f_op", (lhs_low, lhs_high, rhs_low, rhs_high, operation), f64, 0.0);

stub!(f_cmp, "f_cmp", (lhs_low, lhs_high, rhs_low, rhs_high, operation), 0);

async fn dbgprintf(core: &mut ArmCore, ctx: &mut Context, format: u32) -> Result<()> {
    tracing::debug!("dbgprintf({format:#x})");
    let fmt = read_null_terminated_string_bytes(core, format)?;
    let text = sprintf(core, &fmt, (1..).map(|i| core.read_param(i)))?;
    ctx.system.platform().write_stdout(EUC_KR.decode(&text).0.as_bytes());
    Ok(())
}

stub!(wstrcompress, "wstrcompress", (src, len, dst, capacity));

stub!(local_time_offset, "LocalTimeOffset", (daylight), 0);

async fn get_rand(core: &mut ArmCore, ctx: &mut Context, dst: u32, len: u32) -> Result<()> {
    tracing::debug!("GetRand({dst:#x}, {len:#x})");
    let state_ptr = ctx.shell + offset_of!(Shell, random_state) as u32;
    let mut state: u32 = read_generic(core, state_ptr)?;
    for i in 0..(len as i32).max(0) as u32 {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        write_generic(core, dst + i, (state >> 16) as u8)?;
    }
    write_generic(core, state_ptr, state)?;
    Ok(())
}

async fn get_time_ms(_: &mut ArmCore, ctx: &mut Context) -> Result<u32> {
    tracing::debug!("GetTimeMS()");
    Ok(local_time_ms(&ctx.system))
}

async fn get_up_time_ms(core: &mut ArmCore, ctx: &mut Context) -> Result<u32> {
    tracing::debug!("GetUpTimeMS()");
    let boot: u64 = read_generic(core, ctx.shell + offset_of!(Shell, boot_ms) as u32)?;
    Ok(ctx.system.platform().now().raw().saturating_sub(boot) as u32)
}

async fn get_time_seconds(_: &mut ArmCore, ctx: &mut Context) -> Result<u32> {
    tracing::debug!("GetTimeSeconds()");
    Ok(local_time_ms(&ctx.system) / 1_000)
}

async fn get_julian_date(core: &mut ArmCore, ctx: &mut Context, seconds: u32, dst: u32) -> Result<()> {
    tracing::debug!("GetJulianDate({seconds:#x}, {dst:#x})");
    let seconds = if seconds == 0 {
        ctx.system.platform().now().raw() as i64 / 1000 + 9 * 3600
    } else {
        315_964_800 + i64::from(seconds)
    };
    let time = Timestamp::from_second(seconds).map_err(|_| WieError::FatalError("Invalid Julian date".into()))?;
    let date = Offset::UTC.to_datetime(time);
    write_generic(
        core,
        dst,
        JulianDate {
            year: date.year() as u16,
            month: date.month() as u16 - 1,
            day: date.day() as u16,
            hour: date.hour() as u16,
            minute: date.minute() as u16,
            second: date.second() as u16,
            weekday: date.weekday().to_sunday_zero_offset() as u16,
        },
    )?;
    Ok(())
}

async fn sysfree(core: &mut ArmCore, ctx: &mut Context, ptr: u32) -> Result<()> {
    tracing::debug!("sysfree({ptr:#x})");
    free(core, ctx.shell, ptr)
}

async fn get_app_instance(core: &mut ArmCore, ctx: &mut Context) -> Result<u32> {
    tracing::debug!("GetAppInstance()");
    read_generic(core, ctx.shell + offset_of!(Shell, applet) as u32)
}

stub!(strtoul, "strtoul", (src, end, base), 0);

async fn strncpy(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32, len: u32) -> Result<u32> {
    tracing::debug!("strncpy({dst:#x}, {src:#x}, {len:#x})");
    let mut length = 0;
    while length < len {
        let value: u8 = read_generic(core, src + length)?;
        if value == 0 {
            break;
        }
        write_generic(core, dst + length, value)?;
        length += 1;
    }
    core.fill_bytes(dst + length, 0, len - length)?;
    Ok(dst)
}

async fn strncmp(core: &mut ArmCore, _: &mut Context, first: u32, second: u32, len: u32) -> Result<u32> {
    tracing::debug!("strncmp({first:#x}, {second:#x}, {len:#x})");
    compare_bytes(core, first, second, len, true, false)
}

async fn stricmp(core: &mut ArmCore, _: &mut Context, first: u32, second: u32) -> Result<u32> {
    tracing::debug!("stricmp({first:#x}, {second:#x})");
    compare_bytes(core, first, second, u32::MAX, true, true)
}

stub!(strnicmp, "strnicmp", (first, second, len), 0);

stub!(strstr, "strstr", (text, needle), 0);

async fn memcmp(core: &mut ArmCore, _: &mut Context, first: u32, second: u32, len: u32) -> Result<u32> {
    tracing::debug!("memcmp({first:#x}, {second:#x}, {len:#x})");
    compare_bytes(core, first, second, len, false, false)
}

stub!(memchr, "memchr", (src, value, len), 0);

async fn strexpand(core: &mut ArmCore, _: &mut Context, src: u32, count: u32, dst: u32, capacity: u32) -> Result<()> {
    tracing::debug!("strexpand({src:#x}, {count:#x}, {dst:#x}, {capacity:#x})");
    if (capacity as i32) < 2 {
        return Ok(());
    }
    let mut offset = 0;
    let mut written = 0;
    while offset < count && written < capacity / 2 - 1 {
        let lo: u8 = read_generic(core, src + offset)?;
        if lo == 0 {
            break;
        }
        offset += 1;
        let hi = if lo.is_ascii() {
            0
        } else {
            if offset == count {
                break;
            }
            let byte = read_generic(core, src + offset)?;
            if byte == 0 {
                break;
            }
            offset += 1;
            byte
        };
        write_generic(core, dst + 2 * written, u16::from_le_bytes([lo, hi]))?;
        written += 1;
    }
    write_generic(core, dst + 2 * written, 0u16)?;
    Ok(())
}

stub!(stristr, "stristr", (text, needle), 0);

stub!(memstr, "memstr", (text, needle, len), 0);

stub!(wstrncmp, "wstrncmp", (first, second, len), 0);

stub!(strdup, "strdup", (src), 0);

stub!(strbegins, "strbegins", (prefix, text), 0);

stub!(strends, "strends", (suffix, text), 0);

stub!(strchrend, "strchrend", (text, ch), 0);

stub!(strchrsend, "strchrsend", (text, chars), 0);

stub!(memrchr, "memrchr", (src, value, len), 0);

stub!(memchrend, "memchrend", (src, value, len), 0);

stub!(memrchrbegin, "memrchrbegin", (src, value, len), 0);

stub!(strlower, "strlower", (src), 0);

stub!(strupper, "strupper", (src), 0);

stub!(wstricmp, "wstricmp", (first, second), 0);

stub!(wstrnicmp, "wstrnicmp", (first, second, len), 0);

stub!(inet_aton, "inet_aton", (src, address), 0);

stub!(inet_ntoa, "inet_ntoa", (address, dst, len));

stub!(swapl, "swapl", (value), 0);

stub!(swaps, "swaps", (value), 0);

stub!(get_fs_free, "GetFSFree", (total), 0);

stub!(get_ram_free, "GetRAMFree", (total, largest), 0);
