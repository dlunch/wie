use alloc::{collections::BTreeMap, vec, vec::Vec};
use core::mem::{offset_of, size_of};

use jvm::Jvm;
use wipi_types::ktf::mn::{
    MnImageDescriptor,
    literals::{MN_STRING_LITERAL_HEADER, MnCharArrayLiteral, MnStringLiteral},
};

use wie_core_arm::ArmCore;
use wie_jvm_support::JvmSupport;
use wie_util::{ByteRead, Result, WieError, read_generic, write_generic};

use crate::{emulator::IMAGE_BASE, runtime::java::jvm_support::KtfJvmSupport};

pub async fn link_string_literals(core: &mut ArmCore, jvm: &Jvm, image: MnImageDescriptor, relocations: &[u8]) -> Result<()> {
    let relocated_words = relocations
        .as_chunks::<{ size_of::<u32>() }>()
        .0
        .iter()
        .map(|word| IMAGE_BASE + u32::from_le_bytes(*word));

    let mut records = Vec::new();
    for address in relocated_words.clone() {
        let ptr: u32 = read_generic(core, address)?;
        if !ptr.is_multiple_of(size_of::<u32>() as u32)
            || !(image.ptr_symbols..=image.ptr_got_start - size_of::<MnStringLiteral>() as u32).contains(&ptr)
        {
            continue;
        }

        let literal: MnStringLiteral = read_generic(core, ptr)?;
        if literal.ptr_fields != ptr + offset_of!(MnStringLiteral, class_header) as u32
            || literal.class_header != MN_STRING_LITERAL_HEADER
            || literal.offset != 0
            || !literal.ptr_chars.is_multiple_of(size_of::<u32>() as u32)
            || !(image.ptr_symbols..=ptr - size_of::<MnCharArrayLiteral>() as u32).contains(&literal.ptr_chars)
        {
            continue;
        }

        let chars: MnCharArrayLiteral = read_generic(core, literal.ptr_chars)?;
        let ptr_payload = literal.ptr_chars + size_of::<MnCharArrayLiteral>() as u32;
        if chars.ptr_fields != literal.ptr_chars + offset_of!(MnCharArrayLiteral, class_header) as u32
            || chars.class_header != 0
            || chars.length != literal.count
            || chars.length > (ptr - ptr_payload) / size_of::<u16>() as u32
        {
            continue;
        }

        records.push((address, ptr, ptr_payload, chars.length));
    }

    let Some(&(first, ..)) = records.first() else {
        return Ok(());
    };
    // No descriptor or relocated pointer names the pool. A literal directory is a
    // counted run of relocations to self-referencing String/[C records and ends in zero.
    let word_size = size_of::<u32>() as u32;
    let count = records.len() as u32;
    let end = first + count * word_size;
    if read_generic::<u32, _>(core, first - word_size)? != count
        || end >= image.ptr_got_start
        || read_generic::<u32, _>(core, end)? != 0
        || !records
            .iter()
            .zip((first..end).step_by(size_of::<u32>()))
            .all(|(&(address, ..), expected)| address == expected)
    {
        return Err(WieError::FatalError("Invalid KTF MN literal directory".into()));
    }

    let mut literals = BTreeMap::new();
    for (_, ptr, ptr_payload, length) in records {
        let mut payload = vec![0; length as usize * size_of::<u16>()];
        core.read_bytes(ptr_payload, &mut payload)?;
        let utf16 = payload
            .as_chunks::<{ size_of::<u16>() }>()
            .0
            .iter()
            .map(|word| u16::from_le_bytes(*word))
            .collect::<Vec<_>>();
        let instance = match jvm.intern_string(&utf16).await {
            Ok(instance) => instance,
            Err(error) => return Err(JvmSupport::to_wie_err(jvm, error).await),
        };
        literals.insert(ptr, KtfJvmSupport::class_instance_raw(&instance));
    }

    // Both the literal table and generated code refer to these handles.
    let got = (image.ptr_got_start..image.ptr_got_end).step_by(size_of::<u32>());
    for address in relocated_words.chain(got) {
        let ptr: u32 = read_generic(core, address)?;
        if let Some(&replacement) = literals.get(&ptr) {
            write_generic(core, address, replacement)?;
        }
    }

    Ok(())
}
