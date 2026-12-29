use alloc::{vec, vec::Vec};
use core::{mem::size_of, slice};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, ByteWrite, Result, read_generic, write_generic};

use crate::{
    Context, Method, Object, allocate,
    sdk::{ECLASSNOTSUPPORT, EFAILED},
};

const HEX_DIGITS: &[u8; 16] = b"0123456789ABCDEF";

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(core, Object { vt, refs: 1 })
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    query_interface,
    parse_url,
    make_url,
    url_encode,
    url_decode,
    encode_base64,
    decode_base64,
    parse_form_fields
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IWEBUTIL_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IWEBUTIL_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<Object>() as u32)?;
    }
    Ok(refs)
}

stub!(query_interface, "IWEBUTIL_QueryInterface", (this, id, out), ECLASSNOTSUPPORT);

stub!(parse_url, "IWEBUTIL_ParseUrl", (this, url, parts), EFAILED);

stub!(make_url, "IWEBUTIL_MakeUrl", (this, base, relative, result, size), 0);

async fn url_encode(core: &mut ArmCore, _: &mut Context, this: u32, input: u32, input_len: u32, output: u32, output_len: u32) -> Result<u32> {
    tracing::debug!("IWEBUTIL_UrlEncode({this:#x}, {input:#x}, {input_len:#x}, {output:#x}, {output_len:#x})");
    let mut bytes = vec![0; read_generic::<u32, _>(core, input_len)? as usize];
    core.read_bytes(input, &mut bytes)?;
    let capacity = if output == 0 {
        usize::MAX
    } else {
        read_generic::<u32, _>(core, output_len)? as usize
    };
    let mut encoded = Vec::new();
    let mut consumed = 0u32;
    for &byte in &bytes {
        // RFC 2396 unreserved characters pass through.
        let escape = [b'%', HEX_DIGITS[usize::from(byte >> 4)], HEX_DIGITS[usize::from(byte & 0xf)]];
        let unit = if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            slice::from_ref(&byte)
        } else {
            &escape
        };
        if encoded.len() + unit.len() > capacity {
            break;
        }
        encoded.extend_from_slice(unit);
        consumed += 1;
    }
    write_generic(core, input_len, consumed)?;
    write_generic(core, output_len, encoded.len() as u32)?;
    if output != 0 {
        core.write_bytes(output, &encoded)?;
    }
    Ok(output)
}

stub!(url_decode, "IWEBUTIL_UrlDecode", (this, input, input_len, output, output_len), 0);

stub!(encode_base64, "IWEBUTIL_EncodeBase64", (this, input, input_len, output), 0);

stub!(decode_base64, "IWEBUTIL_DecodeBase64", (this, input, output), u32::MAX);

stub!(parse_form_fields, "IWEBUTIL_ParseFormFields", (this, input, fields, max_fields, flags), 0);

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use futures::FutureExt;

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, read_generic, write_generic};

    use crate::{Context, allocate};

    use super::url_encode;

    #[test]
    fn url_encode_escapes_and_stops_at_a_whole_character() -> Result<()> {
        let mut core = ArmCore::new(Default::default())?;
        Allocator::init(&mut core)?;
        let system = System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner);
        let mut ctx = Context { system, shell: 0 };

        let input = allocate(&mut core, *b"a b&\xb0")?;
        let lengths = Allocator::alloc(&mut core, 8)?;
        let output = Allocator::alloc(&mut core, 16)?;
        for (capacity, consumed, expected) in [(16, 5, b"a%20b%26%B0".as_slice()), (7, 3, b"a%20b")] {
            write_generic(&mut core, lengths, [5u32, capacity])?;
            let result = url_encode(&mut core, &mut ctx, 0, input, lengths, output, lengths + 4)
                .now_or_never()
                .unwrap()?;
            assert_eq!(result, output);
            assert_eq!(read_generic::<[u32; 2], _>(&core, lengths)?, [consumed, expected.len() as u32]);
            assert_eq!(&read_generic::<[u8; 16], _>(&core, output)?[..expected.len()], expected);
        }
        write_generic(&mut core, lengths, [5u32, 0])?;
        url_encode(&mut core, &mut ctx, 0, input, lengths, 0, lengths + 4)
            .now_or_never()
            .unwrap()?;
        assert_eq!(read_generic::<[u32; 2], _>(&core, lengths)?, [5, 11]);
        Ok(())
    }
}
