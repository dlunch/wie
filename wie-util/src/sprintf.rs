use alloc::{format, string::String, vec::Vec};

use crate::{ByteRead, Result, read_null_terminated_string_bytes};

const MAX_WIDTH: usize = 4096;

pub fn sprintf(context: &(impl ByteRead + ?Sized), format_bytes: &[u8], args: impl Iterator<Item = Result<u32>>) -> Result<Vec<u8>> {
    let format_string = encoding_rs::EUC_KR.decode(format_bytes).0;
    let result = format_guest(&format_string, args, &mut |ptr, precision| {
        // precision counts guest bytes, not decoded characters
        let mut bytes = read_null_terminated_string_bytes(context, ptr)?;
        bytes.truncate(precision);

        Ok((encoding_rs::EUC_KR.decode(&bytes).0.into_owned(), bytes.len()))
    })?;

    Ok(encoding_rs::EUC_KR.encode(&result).0.into_owned())
}

pub fn format_guest(
    format: &str,
    args: impl Iterator<Item = Result<u32>>,
    read_string: &mut dyn FnMut(u32, usize) -> Result<(String, usize)>,
) -> Result<String> {
    let mut result = String::with_capacity(format.len());
    let mut chars = format.chars();
    let mut arg_iter = args;

    while let Some(x) = chars.next() {
        if x != '%' {
            result.push(x);
            continue;
        }

        let mut spec = String::from("%");
        let mut left = false;
        let mut zero = false;
        let mut width = None;
        let mut precision: Option<usize> = None;
        let mut longs = 0u32;
        loop {
            let Some(c) = chars.next() else {
                // broken format: emit what we have as-is
                result.push_str(&spec);
                break;
            };
            spec.push(c);

            match c {
                '%' => {
                    result.push('%');
                    break;
                }
                'd' | 'i' | 'u' => {
                    // ILP32 ABI: long is one word; only long long occupies two
                    let long = longs >= 2;
                    let raw = if long {
                        next_arg64(&mut arg_iter)?
                    } else {
                        next_arg(&mut arg_iter)? as u64
                    };
                    // core::fmt panics on width >= 65536; guest-controlled width must be clamped
                    let width = width.unwrap_or(0).min(MAX_WIDTH);
                    let (sign, magnitude) = if c == 'u' {
                        ("", raw)
                    } else {
                        let arg = if long { raw as i64 } else { raw as u32 as i32 as i64 };
                        (if arg < 0 { "-" } else { "" }, arg.unsigned_abs())
                    };
                    let digits = match precision {
                        Some(precision) => precision.min(MAX_WIDTH),
                        None if zero && !left => width.saturating_sub(sign.len()),
                        None => 0,
                    };
                    let number = format!("{sign}{magnitude:0digits$}");
                    append_field(&mut result, &number, width.saturating_sub(number.len()), left);
                    break;
                }
                's' => {
                    let ptr = next_arg(&mut arg_iter)?;
                    let (string, len) = if ptr == 0 {
                        (String::from("(null)"), "(null)".len())
                    } else {
                        read_string(ptr, precision.unwrap_or(usize::MAX))?
                    };
                    let width = width.unwrap_or(0).min(MAX_WIDTH);
                    append_field(&mut result, &string, width.saturating_sub(len), left);
                    break;
                }
                'c' => {
                    let character = next_arg(&mut arg_iter)? as u8 as char;
                    let width = width.unwrap_or(0).min(MAX_WIDTH);
                    append_field(&mut result, character.encode_utf8(&mut [0; 4]), width.saturating_sub(1), left);
                    break;
                }
                'x' | 'X' => {
                    let arg = if longs >= 2 {
                        next_arg64(&mut arg_iter)?
                    } else {
                        next_arg(&mut arg_iter)? as u64
                    };
                    let width = width.unwrap_or(0).min(MAX_WIDTH);
                    let hex = if c == 'x' { format!("{arg:x}") } else { format!("{arg:X}") };
                    if zero && !left {
                        result += &format!("{hex:0>width$}");
                    } else {
                        append_field(&mut result, &hex, width.saturating_sub(hex.len()), left);
                    }
                    break;
                }
                'l' => longs += 1,
                '.' => precision = Some(0),
                '*' if precision.is_some() => precision = Some(next_arg(&mut arg_iter)? as usize),
                '0'..='9' if precision.is_some() => {
                    precision = precision.map(|x: usize| x.saturating_mul(10).saturating_add(c.to_digit(10).unwrap() as usize))
                }
                '-' if width.is_none() && precision.is_none() => left = true,
                '0' if width.is_none() => zero = true,
                '0'..='9' => width = Some(width.unwrap_or(0).saturating_mul(10).saturating_add(c.to_digit(10).unwrap() as usize)),
                _ => {
                    tracing::warn!("unsupported format specifier: {spec}");
                    result.push_str(&spec);
                    break;
                }
            }
        }
    }

    Ok(result)
}

fn append_field(result: &mut String, value: &str, padding: usize, left: bool) {
    if left {
        result.push_str(value);
    }
    result.extend(core::iter::repeat_n(' ', padding));
    if !left {
        result.push_str(value);
    }
}

fn next_arg(arg_iter: &mut impl Iterator<Item = Result<u32>>) -> Result<u32> {
    Ok(arg_iter.next().transpose()?.unwrap_or_else(|| {
        tracing::warn!("printf: more format specifiers than arguments");
        0
    }))
}

// long arguments occupy two consecutive words, low word first
fn next_arg64(arg_iter: &mut impl Iterator<Item = Result<u32>>) -> Result<u64> {
    let low = next_arg(arg_iter)? as u64;
    let high = next_arg(arg_iter)? as u64;

    Ok((high << 32) | low)
}

#[cfg(test)]
mod test {
    use alloc::{
        string::{String, ToString},
        vec,
        vec::Vec,
    };

    use crate::{ByteRead, Result, WieError};

    struct GuestMemory {
        bytes: Vec<u8>,
    }

    impl ByteRead for GuestMemory {
        fn read_bytes(&self, address: u32, result: &mut [u8]) -> Result<usize> {
            let start = address as usize;
            let end = start + result.len();
            if end > self.bytes.len() {
                return Err(WieError::InvalidMemoryAccess(address));
            }

            result.copy_from_slice(&self.bytes[start..end]);
            Ok(result.len())
        }
    }

    fn format(format_string: &str, args: &[u32]) -> Result<String> {
        super::format_guest(format_string, args.iter().copied().map(Ok), &mut |_, _| Ok(("stub".to_string(), 4)))
    }

    #[test]
    fn test_width_and_zero_flag() -> Result<()> {
        assert_eq!(format("%02d", &[1])?, "01");
        assert_eq!(format("%10d", &[42])?, "        42");
        assert_eq!(format("%d", &[0xffff_ffff])?, "-1");
        assert_eq!(format("%08x", &[0xbeef])?, "0000beef");
        assert_eq!(format("%8x", &[0xbeef])?, "    beef");
        assert_eq!(format("%06d", &[(-42i32) as u32])?, "-00042");
        assert_eq!(format("%6d", &[(-42i32) as u32])?, "   -42");
        assert_eq!(
            format("|%-06.3d|%-08X|%-3c|", &[(-7i32) as u32, 0xbeef, b'A' as u32])?,
            "|-007  |BEEF    |A  |"
        );

        Ok(())
    }

    #[test]
    fn test_i_upper_hex_and_integer_precision() -> Result<()> {
        assert_eq!(format("ch0%i.dat", &[3])?, "ch03.dat");
        assert_eq!(format("%i", &[0xffff_ffff])?, "-1");
        assert_eq!(format("%X %08X", &[0xbeef, 0xbeef])?, "BEEF 0000BEEF");
        assert_eq!(format("%.3d %.3u %.3i", &[7, 7, (-7i32) as u32])?, "007 007 -007");
        assert_eq!(format("%6.3d|%06.3d", &[7, 7])?, "   007|   007");
        assert_eq!(format("%.2d", &[1234])?, "1234");

        Ok(())
    }

    #[test]
    fn test_long_specifiers() -> Result<()> {
        // ILP32: long is one word, so %ld must not shift later arguments
        assert_eq!(format("%ld", &[0xffff_ffff])?, "-1");
        assert_eq!(format("%lu", &[0xffff_ffff])?, "4294967295");
        assert_eq!(format("%ld %d", &[1, 42])?, "1 42");

        // long long arguments are two words, low first
        assert_eq!(format("%lld", &[0xffff_ffff, 0xffff_ffff])?, "-1");
        assert_eq!(format("%llu", &[0xffff_ffff, 0xffff_ffff])?, "18446744073709551615");
        assert_eq!(format("%llx", &[0x9abc_def0, 0x1234_5678])?, "123456789abcdef0");
        assert_eq!(format("%lld %d", &[1, 0, 42])?, "1 42");

        Ok(())
    }

    #[test]
    fn sprintf_formats_euc_kr_guest_strings_and_values() -> Result<()> {
        let mut memory = GuestMemory { bytes: vec![0; 0x100] };
        let guest_string = encoding_rs::EUC_KR.encode("세계").0;
        memory.bytes[0x40..0x40 + guest_string.len()].copy_from_slice(&guest_string);
        memory.bytes[0x40 + guest_string.len()] = 0;

        let format = encoding_rs::EUC_KR.encode("안녕 %s %c %d %u %x %.2s %.*s").0;
        let result = super::sprintf(
            &memory,
            &format,
            [0x40, b'A' as u32, (-7i32) as u32, 42, 0xbeef, 0x40, 4, 0x40].into_iter().map(Ok),
        )?;

        let expected = "안녕 세계 A -7 42 beef 세 세계";
        assert_eq!(encoding_rs::EUC_KR.decode(&result).0, expected);
        assert_eq!(result, encoding_rs::EUC_KR.encode(expected).0.into_owned());
        let result = super::sprintf(&memory, b"|%-6.2s|", [Ok(0x40)].into_iter())?;
        assert_eq!(result, encoding_rs::EUC_KR.encode("|세    |").0.into_owned());

        Ok(())
    }
}
