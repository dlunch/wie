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
const PHONE_EPOCH_SECONDS: i64 = 315_964_800; // 1980-01-06 00:00:00 in Unix seconds.

const FO_ADD: u32 = 0;
const FO_SUB: u32 = 1;
const FO_MUL: u32 = 2;
const FO_DIV: u32 = 3;
const FO_CMP_L: u32 = 4;
const FO_CMP_LE: u32 = 5;
const FO_CMP_E: u32 = 6;
const FO_CMP_G: u32 = 7;
const FO_CMP_GE: u32 = 8;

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
    aee_realloc,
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
    vsprintf,
    vsnprintf,
    snprintf,
    julian_to_seconds,
    strlcpy,
    strlcat,
    wstrlcpy,
    wstrlcat,
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Allocation {
    next: u32,
    size: u32,
}

pub fn malloc(core: &mut ArmCore, shell: u32, size: u32) -> Result<u32> {
    let Some(total) = size.checked_add(size_of::<Allocation>() as u32) else {
        return Ok(0);
    };
    let base = match Allocator::alloc_list(core, total) {
        Err(WieError::AllocationFailure) => return Ok(0),
        result => result?,
    };
    let head = shell + offset_of!(Shell, allocations) as u32;
    let next = read_generic(core, head)?;
    write_generic(core, base, Allocation { next, size })?;
    let ptr = base + size_of::<Allocation>() as u32;
    core.fill_bytes(ptr, 0, size)?;
    let counter = shell + offset_of!(Shell, allocated_bytes) as u32;
    let used: u32 = read_generic(core, counter)?;
    write_generic(core, counter, used + size)?;
    write_generic(core, head, base)?;
    Ok(ptr)
}

pub fn free(core: &mut ArmCore, shell: u32, ptr: u32) -> Result<()> {
    // The list arena also holds emulator records. Follow only blocks issued by the BREW heap.
    let mut link = shell + offset_of!(Shell, allocations) as u32;
    loop {
        let base: u32 = read_generic(core, link)?;
        if base == 0 {
            break;
        }
        if base + size_of::<Allocation>() as u32 != ptr {
            link = base + offset_of!(Allocation, next) as u32;
            continue;
        }
        let block: Allocation = read_generic(core, base)?;
        let total = block.size + size_of::<Allocation>() as u32;
        if !Allocator::is_allocated(core, base, total)? {
            break;
        }
        let counter = shell + offset_of!(Shell, allocated_bytes) as u32;
        let used: u32 = read_generic(core, counter)?;
        Allocator::free(core, base, total)?;
        write_generic(core, link, block.next)?;
        return write_generic(core, counter, used - block.size);
    }
    tracing::warn!("FREE ignored pointer {ptr:#x} outside the live BREW allocations");
    Ok(())
}

fn realloc(core: &mut ArmCore, shell: u32, ptr: u32, size: u32) -> Result<u32> {
    if ptr == 0 {
        return malloc(core, shell, size);
    }
    if size == 0 {
        free(core, shell, ptr)?;
        return Ok(0);
    }
    let block: Allocation = read_generic(core, ptr - size_of::<Allocation>() as u32)?;
    let new_ptr = malloc(core, shell, size)?;
    if new_ptr == 0 {
        return Ok(0);
    }
    core.copy_bytes(new_ptr, ptr, size.min(block.size))?;
    free(core, shell, ptr)?;
    Ok(new_ptr)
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

fn compress_wide(core: &mut ArmCore, src: u32, count: u32, dst: u32, capacity: u32) -> Result<()> {
    if (capacity as i32) <= 0 {
        return Ok(());
    }
    let mut offset = 0;
    for index in 0..count {
        let unit: u16 = read_generic(core, src + 2 * index)?;
        if unit == 0 {
            break;
        }
        let bytes = unit.to_le_bytes();
        let width = if bytes[1] == 0 { 1 } else { 2 };
        if offset + width >= capacity {
            break;
        }
        core.write_bytes(dst + offset, &bytes[..width as usize])?;
        offset += width;
    }
    write_generic(core, dst + offset, 0u8)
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

fn local_time_ms(system: &System) -> u64 {
    // Korean handset local time is UTC+9 year-round.
    system.platform().now().raw() + 9 * 3_600_000
}

async fn memmove(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32, len: u32) -> Result<u32> {
    tracing::debug!("MEMMOVE({dst:#x}, {src:#x}, {len:#x})");
    core.copy_bytes(dst, src, len)?;
    Ok(dst)
}

async fn memset(core: &mut ArmCore, _: &mut Context, dst: u32, value: u32, len: u32) -> Result<u32> {
    tracing::debug!("MEMSET({dst:#x}, {value:#x}, {len:#x})");
    core.fill_bytes(dst, value as u8, len)?;
    Ok(dst)
}

async fn strcpy(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32) -> Result<u32> {
    tracing::debug!("STRCPY({dst:#x}, {src:#x})");
    let value = read_null_terminated_string_bytes(core, src)?;
    write_null_terminated_string_bytes(core, dst, &value)?;
    Ok(dst)
}

async fn strcat(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32) -> Result<u32> {
    tracing::debug!("STRCAT({dst:#x}, {src:#x})");
    let value = read_null_terminated_string_bytes(core, src)?;
    let offset = read_null_terminated_string_bytes(core, dst)?.len() as u32;
    write_null_terminated_string_bytes(core, dst + offset, &value)?;
    Ok(dst)
}

async fn strcmp(core: &mut ArmCore, _: &mut Context, first: u32, second: u32) -> Result<u32> {
    tracing::debug!("STRCMP({first:#x}, {second:#x})");
    compare_bytes(core, first, second, u32::MAX, true, false)
}

async fn strlen(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("STRLEN({src:#x})");
    Ok(read_null_terminated_string_bytes(core, src)?.len() as u32)
}

async fn strchr(core: &mut ArmCore, _: &mut Context, src: u32, ch: u32) -> Result<u32> {
    tracing::debug!("STRCHR({src:#x}, {ch:#x})");
    let mut cursor = src;
    loop {
        let value: u8 = read_generic(core, cursor)?;
        if value == ch as u8 {
            return Ok(cursor);
        }
        if value == 0 {
            return Ok(0);
        }
        cursor += 1;
    }
}

async fn strrchr(core: &mut ArmCore, _: &mut Context, src: u32, ch: u32) -> Result<u32> {
    tracing::debug!("STRRCHR({src:#x}, {ch:#x})");
    let mut cursor = src;
    let mut last = 0;
    loop {
        let value: u8 = read_generic(core, cursor)?;
        if value == ch as u8 {
            last = cursor;
        }
        if value == 0 {
            return Ok(last);
        }
        cursor += 1;
    }
}

async fn aee_sprintf(core: &mut ArmCore, _: &mut Context, dst: u32, format: u32) -> Result<u32> {
    tracing::debug!("SPRINTF({dst:#x}, {format:#x})");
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
    tracing::debug!("WSTRCPY({dst:#x}, {src:#x})");
    let length = wide_length(core, src)?;
    core.copy_bytes(dst, src, (length + 1) * 2)?;
    Ok(dst)
}

async fn wstrcat(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32) -> Result<u32> {
    tracing::debug!("WSTRCAT({dst:#x}, {src:#x})");
    let length = wide_length(core, src)?;
    let offset = wide_length(core, dst)? * 2;
    core.copy_bytes(dst + offset, src, (length + 1) * 2)?;
    Ok(dst)
}

stub!(wstrcmp, "WSTRCMP", (first, second), 0);

async fn wstrlen(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("WSTRLEN({src:#x})");
    wide_length(core, src)
}

async fn wstrchr(core: &mut ArmCore, _: &mut Context, src: u32, ch: u32) -> Result<u32> {
    tracing::debug!("WSTRCHR({src:#x}, {ch:#x})");
    let mut cursor = src;
    loop {
        let value: u16 = read_generic(core, cursor)?;
        if value == ch as u16 {
            return Ok(cursor);
        }
        if value == 0 {
            return Ok(0);
        }
        cursor += 2;
    }
}

stub!(wstrrchr, "WSTRRCHR", (src, ch), 0);

async fn wsprintf(core: &mut ArmCore, _: &mut Context, dst: u32, capacity: u32, format: u32) -> Result<()> {
    tracing::debug!("WSPRINTF({dst:#x}, {capacity:#x}, {format:#x})");
    let format = wide_string(core, format)?;
    let text = if format.contains("%f") {
        String::new()
    } else {
        format_guest(&format, (3..).map(|i| core.read_param(i)), &mut |ptr, _| {
            let text = wide_string(core, ptr)?;
            let len = text.chars().count();
            Ok((text, len))
        })?
    };
    write_wide(core, dst, capacity, encode_wide(&text).into_iter())?;
    Ok(())
}

async fn strtowstr(core: &mut ArmCore, _: &mut Context, src: u32, dst: u32, capacity: u32) -> Result<u32> {
    tracing::debug!("STRTOWSTR({src:#x}, {dst:#x}, {capacity:#x})");
    if (capacity as i32) > 0 {
        let bytes = read_null_terminated_string_bytes(core, src)?;
        write_wide(core, dst, capacity, expanded_units(&bytes))?;
    }
    Ok(dst)
}

async fn wstrtostr(core: &mut ArmCore, _: &mut Context, src: u32, dst: u32, capacity: u32) -> Result<u32> {
    tracing::debug!("WSTRTOSTR({src:#x}, {dst:#x}, {capacity:#x})");
    compress_wide(core, src, u32::MAX, dst, capacity)?;
    Ok(dst)
}

stub!(wstrtofloat, "WSTRTOFLOAT", (src), f64, 0.0);

stub!(floattowstr, "FLOATTOWSTR", (value_low, value_high, dst, capacity), 0);

stub!(utf8towstr, "UTF8TOWSTR", (src, len, dst, capacity), 0);

stub!(wstrtoutf8, "WSTRTOUTF8", (src, len, dst, capacity), 0);

async fn wstrlower(core: &mut ArmCore, _: &mut Context, dst: u32) -> Result<()> {
    tracing::debug!("WSTRLOWER({dst:#x})");
    ascii_case(core, dst, u8::to_ascii_lowercase)
}

async fn wstrupper(core: &mut ArmCore, _: &mut Context, dst: u32) -> Result<()> {
    tracing::debug!("WSTRUPPER({dst:#x})");
    ascii_case(core, dst, u8::to_ascii_uppercase)
}

stub!(chartype, "GETCHTYPE", (ch), 0);

async fn setup_native_image(core: &mut ArmCore, ctx: &mut Context, class_id: u32, src: u32, info: u32, realloc: u32) -> Result<u32> {
    tracing::debug!("CONVERTBMP({class_id:#x}, {src:#x}, {info:#x}, {realloc:#x})");
    display::convert_bmp(core, ctx.shell, class_id, src, info, realloc)
}

async fn aee_malloc(core: &mut ArmCore, ctx: &mut Context, size: u32) -> Result<u32> {
    tracing::debug!("MALLOC({size:#x})");
    malloc(core, ctx.shell, size)
}

async fn aee_free(core: &mut ArmCore, ctx: &mut Context, ptr: u32) -> Result<()> {
    tracing::debug!("FREE({ptr:#x})");
    free(core, ctx.shell, ptr)
}

stub!(wstrdup, "WSTRDUP", (src), 0);

async fn aee_realloc(core: &mut ArmCore, ctx: &mut Context, ptr: u32, size: u32) -> Result<u32> {
    tracing::debug!("REALLOC({ptr:#x}, {size:#x})");
    realloc(core, ctx.shell, ptr, size)
}

stub!(wwritelongex, "WWRITELONGEX", (dst, value, pad, remaining), 0);

async fn wstrsize(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("WSTRSIZE({src:#x})");
    let length = wide_length(core, src)?;
    Ok(if length == 0 { 0 } else { (length + 1) * 2 })
}

async fn wstrncopyn(core: &mut ArmCore, _: &mut Context, dst: u32, capacity: u32, src: u32, count: u32) -> Result<u32> {
    tracing::debug!("WSTRNCOPYN({dst:#x}, {capacity:#x}, {src:#x}, {count:#x})");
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

async fn oemstr_len(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("OEMSTRLEN({src:#x})");
    if src == 0 {
        return Ok(0);
    }
    let bytes = read_null_terminated_string_bytes(core, src)?;
    Ok(expanded_units(&bytes).count() as u32)
}

async fn oemstr_size(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("OEMSTRSIZE({src:#x})");
    if src == 0 {
        return Ok(0);
    }
    let length = read_null_terminated_string_bytes(core, src)?.len() as u32;
    Ok(if length == 0 { 0 } else { length + 1 })
}

async fn get_aee_version(core: &mut ArmCore, _: &mut Context, dst: u32, capacity: u32, flags: u32) -> Result<u32> {
    tracing::debug!("GETAEEVERSION({dst:#x}, {capacity:#x}, {flags:#x})");
    let version = "2.1.0.0";
    if dst != 0 && (capacity as i32) > 0 {
        if flags & GAV_LATIN1 != 0 {
            let len = version.len().min(capacity as usize - 1);
            write_null_terminated_string_bytes(core, dst, &version.as_bytes()[..len])?;
        } else {
            write_wide(core, dst, capacity, version.encode_utf16())?;
        }
    }
    Ok(0x0201_0000)
}

async fn atoi(core: &mut ArmCore, _: &mut Context, src: u32) -> Result<u32> {
    tracing::debug!("ATOI({src:#x})");
    if src == 0 {
        return Ok(0);
    }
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

stub!(
    f_op,
    match operation {
        FO_ADD => "FADD",
        FO_SUB => "FSUB",
        FO_MUL => "FMUL",
        FO_DIV => "FDIV",
        _ => "f_op",
    },
    (lhs_low, lhs_high, rhs_low, rhs_high, operation),
    f64,
    0.0
);

stub!(
    f_cmp,
    match operation {
        FO_CMP_L => "FCMP_L",
        FO_CMP_LE => "FCMP_LE",
        FO_CMP_E => "FCMP_E",
        FO_CMP_G => "FCMP_G",
        FO_CMP_GE => "FCMP_GE",
        _ => "f_cmp",
    },
    (lhs_low, lhs_high, rhs_low, rhs_high, operation),
    0
);

async fn dbgprintf(core: &mut ArmCore, ctx: &mut Context, format: u32) -> Result<()> {
    tracing::debug!("DBGPRINTF({format:#x})");
    let fmt = read_null_terminated_string_bytes(core, format)?;
    let text = sprintf(core, &fmt, (1..).map(|i| core.read_param(i)))?;
    ctx.system.platform().write_stdout(EUC_KR.decode(&text).0.as_bytes());
    Ok(())
}

async fn wstrcompress(core: &mut ArmCore, _: &mut Context, src: u32, count: u32, dst: u32, capacity: u32) -> Result<()> {
    tracing::debug!("WSTRCOMPRESS({src:#x}, {count:#x}, {dst:#x}, {capacity:#x})");
    compress_wide(core, src, count, dst, capacity)
}

stub!(local_time_offset, "LOCALTIMEOFFSET", (daylight), 0);

async fn get_rand(core: &mut ArmCore, ctx: &mut Context, dst: u32, len: u32) -> Result<()> {
    tracing::debug!("GETRAND({dst:#x}, {len:#x})");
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
    tracing::debug!("GETTIMEMS()");
    Ok((local_time_ms(&ctx.system) % 86_400_000) as u32)
}

async fn get_up_time_ms(core: &mut ArmCore, ctx: &mut Context) -> Result<u32> {
    tracing::debug!("GETUPTIMEMS()");
    let boot: u64 = read_generic(core, ctx.shell + offset_of!(Shell, boot_ms) as u32)?;
    Ok(ctx.system.platform().now().raw().saturating_sub(boot) as u32)
}

async fn get_time_seconds(_: &mut ArmCore, ctx: &mut Context) -> Result<u32> {
    tracing::debug!("GETTIMESECONDS()");
    let seconds = (local_time_ms(&ctx.system) / 1_000) as i64 - PHONE_EPOCH_SECONDS;
    // Zero selects the current date in GETJULIANDATE even for clocks outside the uint32 range.
    Ok(u32::try_from(seconds).unwrap_or(0))
}

async fn get_julian_date(core: &mut ArmCore, ctx: &mut Context, seconds: u32, dst: u32) -> Result<()> {
    tracing::debug!("GETJULIANDATE({seconds:#x}, {dst:#x})");
    let seconds = if seconds == 0 {
        (local_time_ms(&ctx.system) / 1_000) as i64
    } else {
        PHONE_EPOCH_SECONDS + i64::from(seconds)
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
    tracing::debug!("SYSFREE({ptr:#x})");
    free(core, ctx.shell, ptr)
}

async fn get_app_instance(core: &mut ArmCore, ctx: &mut Context) -> Result<u32> {
    tracing::debug!("GETAPPINSTANCE()");
    read_generic(core, ctx.shell + offset_of!(Shell, applet) as u32)
}

stub!(strtoul, "STRTOUL", (src, end, base), 0);

async fn strncpy(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32, len: u32) -> Result<u32> {
    tracing::debug!("STRNCPY({dst:#x}, {src:#x}, {len:#x})");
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
    tracing::debug!("STRNCMP({first:#x}, {second:#x}, {len:#x})");
    compare_bytes(core, first, second, len, true, false)
}

async fn stricmp(core: &mut ArmCore, _: &mut Context, first: u32, second: u32) -> Result<u32> {
    tracing::debug!("STRICMP({first:#x}, {second:#x})");
    compare_bytes(core, first, second, u32::MAX, true, true)
}

stub!(strnicmp, "STRNICMP", (first, second, len), 0);

async fn strstr(core: &mut ArmCore, _: &mut Context, text: u32, needle: u32) -> Result<u32> {
    tracing::debug!("STRSTR({text:#x}, {needle:#x})");
    let text_bytes = read_null_terminated_string_bytes(core, text)?;
    let needle_bytes = read_null_terminated_string_bytes(core, needle)?;
    let offset = (0..=text_bytes.len()).find(|&offset| text_bytes[offset..].starts_with(&needle_bytes));
    Ok(offset.map_or(0, |offset| text + offset as u32))
}

async fn memcmp(core: &mut ArmCore, _: &mut Context, first: u32, second: u32, len: u32) -> Result<u32> {
    tracing::debug!("MEMCMP({first:#x}, {second:#x}, {len:#x})");
    compare_bytes(core, first, second, len, false, false)
}

stub!(memchr, "MEMCHR", (src, value, len), 0);

async fn strexpand(core: &mut ArmCore, _: &mut Context, src: u32, count: u32, dst: u32, capacity: u32) -> Result<()> {
    tracing::debug!("STREXPAND({src:#x}, {count:#x}, {dst:#x}, {capacity:#x})");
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

stub!(stristr, "STRISTR", (text, needle), 0);

stub!(memstr, "MEMSTR", (text, needle, len), 0);

stub!(wstrncmp, "WSTRNCMP", (first, second, len), 0);

stub!(strdup, "STRDUP", (src), 0);

stub!(strbegins, "STRBEGINS", (prefix, text), 0);

stub!(strends, "STRENDS", (suffix, text), 0);

stub!(strchrend, "STRCHREND", (text, ch), 0);

stub!(strchrsend, "STRCHRSEND", (text, chars), 0);

stub!(memrchr, "MEMRCHR", (src, value, len), 0);

stub!(memchrend, "MEMCHREND", (src, value, len), 0);

stub!(memrchrbegin, "MEMRCHRBEGIN", (src, value, len), 0);

stub!(strlower, "STRLOWER", (src), 0);

stub!(strupper, "STRUPPER", (src), 0);

stub!(wstricmp, "WSTRICMP", (first, second), 0);

stub!(wstrnicmp, "WSTRNICMP", (first, second, len), 0);

stub!(inet_aton, "INET_ATON", (src, address), 0);

stub!(inet_ntoa, "INET_NTOA", (address, dst, len));

stub!(swapl, "SWAPL", (value), 0);

stub!(swaps, "SWAPS", (value), 0);

stub!(get_fs_free, "GETFSFREE", (total), 0);

stub!(get_ram_free, "GETRAMFREE", (total, largest), 0);

stub!(vsprintf, "VSPRINTF", (dst, format, args), 0);

stub!(vsnprintf, "VSNPRINTF", (dst, capacity, format, args), 0);

async fn snprintf(core: &mut ArmCore, _: &mut Context, dst: u32, capacity: u32, format: u32) -> Result<u32> {
    tracing::debug!("SNPRINTF({dst:#x}, {capacity:#x}, {format:#x})");
    let fmt = read_null_terminated_string_bytes(core, format)?;
    // AEEStdLib.h specifies that SNPRINTF returns -1 without writing if the format contains %f.
    if fmt.windows(2).any(|part| part == b"%f") {
        return Ok(u32::MAX);
    }
    let text = sprintf(core, &fmt, (3..).map(|i| core.read_param(i)))?;
    // A null buffer measures the space the text needs, terminator included.
    if dst == 0 {
        return Ok(text.len() as u32 + 1);
    }
    if capacity == 0 {
        return Ok(0);
    }
    let len = text.len().min(capacity as usize - 1);
    write_null_terminated_string_bytes(core, dst, &text[..len])?;
    Ok(len as u32)
}

stub!(julian_to_seconds, "JULIANTOSECONDS", (date), 0);

async fn strlcpy(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32, capacity: u32) -> Result<u32> {
    tracing::debug!("STRLCPY({dst:#x}, {src:#x}, {capacity:#x})");
    let value = read_null_terminated_string_bytes(core, src)?;
    if capacity != 0 {
        let len = value.len().min(capacity as usize - 1);
        write_null_terminated_string_bytes(core, dst, &value[..len])?;
    }
    Ok(value.len() as u32)
}

async fn strlcat(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32, capacity: u32) -> Result<u32> {
    tracing::debug!("STRLCAT({dst:#x}, {src:#x}, {capacity:#x})");
    let value = read_null_terminated_string_bytes(core, src)?;
    let offset = (read_null_terminated_string_bytes(core, dst)?.len() as u32).min(capacity);
    if offset < capacity {
        let len = value.len().min((capacity - offset) as usize - 1);
        write_null_terminated_string_bytes(core, dst + offset, &value[..len])?;
    }
    Ok(offset + value.len() as u32)
}

async fn wstrlcpy(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32, capacity: u32) -> Result<u32> {
    tracing::debug!("WSTRLCPY({dst:#x}, {src:#x}, {capacity:#x})");
    let length = wide_length(core, src)?;
    if capacity != 0 {
        let count = length.min(capacity - 1);
        core.copy_bytes(dst, src, count * 2)?;
        write_generic(core, dst + count * 2, 0u16)?;
    }
    Ok(length)
}

async fn wstrlcat(core: &mut ArmCore, _: &mut Context, dst: u32, src: u32, capacity: u32) -> Result<u32> {
    tracing::debug!("WSTRLCAT({dst:#x}, {src:#x}, {capacity:#x})");
    let length = wide_length(core, src)?;
    let offset = wide_length(core, dst)?.min(capacity);
    if offset < capacity {
        let count = length.min(capacity - offset - 1);
        let end = dst + offset * 2;
        core.copy_bytes(end, src, count * 2)?;
        write_generic(core, end + count * 2, 0u16)?;
    }
    Ok(offset + length)
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;
    use core::mem::size_of;

    use bytemuck::Zeroable;
    use futures::FutureExt;

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{ByteRead, ByteWrite, Result, read_generic, read_null_terminated_string_bytes, write_generic};

    use crate::{Context, allocate, shell::Shell};

    use super::{Allocation, compress_wide, free, malloc, realloc, snprintf, strlcat, strlcpy, wstrlcat, wstrlcpy};

    #[test]
    fn free_releases_only_live_brew_blocks() -> Result<()> {
        let mut core = ArmCore::new(Default::default())?;
        Allocator::init(&mut core)?;
        let shell = allocate(&mut core, Shell::zeroed())?;
        let first = malloc(&mut core, shell, 16)?;
        let second = malloc(&mut core, shell, 4)?;
        let foreign = Allocator::alloc_list(&mut core, 16)?;
        for ptr in [0x5a, first + 4, foreign + size_of::<Allocation>() as u32] {
            free(&mut core, shell, ptr)?;
        }
        assert_eq!(read_generic::<Shell, _>(&core, shell)?.allocated_bytes, 20);
        assert!(Allocator::is_allocated(&core, foreign, 16)?);
        free(&mut core, shell, first)?;
        free(&mut core, shell, first)?;
        assert_eq!(read_generic::<Shell, _>(&core, shell)?.allocated_bytes, 4);
        free(&mut core, shell, second)?;
        assert_eq!(read_generic::<Shell, _>(&core, shell)?.allocated_bytes, 0);
        Ok(())
    }

    #[test]
    fn realloc_moves_contents_and_releases_the_old_block() -> Result<()> {
        let mut core = ArmCore::new(Default::default())?;
        Allocator::init(&mut core)?;
        let shell = allocate(&mut core, Shell::zeroed())?;
        let small = realloc(&mut core, shell, 0, 4)?;
        core.write_bytes(small, b"abcd")?;
        let large = realloc(&mut core, shell, small, 8)?;
        let mut contents = [0; 8];
        core.read_bytes(large, &mut contents)?;
        assert_eq!(&contents, b"abcd\0\0\0\0");
        assert_eq!(read_generic::<Shell, _>(&core, shell)?.allocated_bytes, 8);
        assert_eq!(realloc(&mut core, shell, large, 0)?, 0);
        assert_eq!(read_generic::<Shell, _>(&core, shell)?.allocated_bytes, 0);
        Ok(())
    }

    #[test]
    fn compress_wide_stops_at_count_capacity_and_terminator() -> Result<()> {
        let mut core = ArmCore::new(Default::default())?;
        Allocator::init(&mut core)?;
        let src = allocate(&mut core, [u16::from(b'a'), u16::from_le_bytes([0xb0, 0xa1]), u16::from(b'b'), 0])?;
        let dst = Allocator::alloc(&mut core, 8)?;
        for (count, capacity, expected) in [(u32::MAX, 8, b"a\xb0\xa1b".as_slice()), (2, 8, b"a\xb0\xa1"), (u32::MAX, 3, b"a")] {
            write_generic(&mut core, dst, [0xffu8; 8])?;
            compress_wide(&mut core, src, count, dst, capacity)?;
            assert_eq!(read_null_terminated_string_bytes(&core, dst)?, expected);
        }
        Ok(())
    }

    #[test]
    fn sized_string_functions_truncate_and_report_lengths() -> Result<()> {
        let mut core = ArmCore::new(Default::default())?;
        Allocator::init(&mut core)?;
        let system = System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner);
        let mut ctx = Context { system, shell: 0 };

        let src = allocate(&mut core, *b"abcdef\0")?;
        let dst = Allocator::alloc(&mut core, 8)?;
        assert_eq!(strlcpy(&mut core, &mut ctx, dst, src, 4).now_or_never().unwrap()?, 6);
        assert_eq!(read_null_terminated_string_bytes(&core, dst)?, b"abc");
        assert_eq!(strlcat(&mut core, &mut ctx, dst, src, 6).now_or_never().unwrap()?, 9);
        assert_eq!(read_null_terminated_string_bytes(&core, dst)?, b"abcab");
        assert_eq!(strlcat(&mut core, &mut ctx, dst, src, 3).now_or_never().unwrap()?, 9);
        assert_eq!(read_null_terminated_string_bytes(&core, dst)?, b"abcab");
        assert_eq!(snprintf(&mut core, &mut ctx, dst, 3, src).now_or_never().unwrap()?, 2);
        assert_eq!(read_null_terminated_string_bytes(&core, dst)?, b"ab");
        assert_eq!(snprintf(&mut core, &mut ctx, 0, 0, src).now_or_never().unwrap()?, 7);

        let wide_src = allocate(&mut core, [u16::from(b'a'), u16::from(b'b'), u16::from(b'c'), 0])?;
        let wide_dst = Allocator::alloc(&mut core, 8)?;
        assert_eq!(wstrlcpy(&mut core, &mut ctx, wide_dst, wide_src, 3).now_or_never().unwrap()?, 3);
        assert_eq!(read_generic::<[u16; 3], _>(&core, wide_dst)?, [u16::from(b'a'), u16::from(b'b'), 0]);
        assert_eq!(wstrlcat(&mut core, &mut ctx, wide_dst, wide_src, 4).now_or_never().unwrap()?, 5);
        let expected = [u16::from(b'a'), u16::from(b'b'), u16::from(b'a'), 0];
        assert_eq!(read_generic::<[u16; 4], _>(&core, wide_dst)?, expected);
        Ok(())
    }
}
