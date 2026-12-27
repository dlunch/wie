use alloc::{collections::BTreeSet, format};
use core::mem::{offset_of, size_of};

use bytemuck::pod_read_unaligned;
use jvm::Jvm;
use wipi_types::ktf::mn::{MN_IMAGE_MARKER, MnImageDescriptor, MnImageHeader};

use wie_backend::System;
use wie_core_arm::ArmCore;
use wie_util::{Result, WieError, read_generic};

use crate::runtime::{
    image::IMAGE_BASE,
    wipi_c::{interface::get_mn_wipic_interface, register_wipic_svc_handler},
};

use super::{
    install_mn_platform,
    linker::link_classes,
    literals::link_string_literals,
    thread_context::{set_mn_thread_context_slot, set_mn_wipic_table},
};

pub struct MnImageLayout {
    pub image_offset: usize,
    pub got_start: usize,
}

pub fn probe_mn(data: &[u8], bss_size: u32) -> Option<MnImageLayout> {
    let (header, payload) = data.split_at_checked(size_of::<MnImageHeader>())?;
    let header: MnImageHeader = pod_read_unaligned(header);
    if u32::from_le(header.bss_size) != bss_size {
        return None;
    }
    let count = u32::from_le(header.relocation_count) as usize;
    let relocation_size = count.checked_mul(size_of::<u32>())?;
    let image = payload.get(relocation_size..)?;
    let descriptor: MnImageDescriptor = pod_read_unaligned(image.get(..size_of::<MnImageDescriptor>())?);
    let got_start = u32::from_le(descriptor.ptr_got_start) as usize;
    let entry = (u32::from_le(descriptor.fn_entry) & !1) as usize;
    if u32::from_le(descriptor.marker1) != MN_IMAGE_MARKER
        || u32::from_le(descriptor.marker2) != MN_IMAGE_MARKER
        || u32::from_le(descriptor.ptr_got_end) as usize != image.len()
        || !got_start.is_multiple_of(size_of::<u32>())
        || !(size_of::<MnImageDescriptor>()..got_start).contains(&entry)
        || !image.get(got_start..)?.len().is_multiple_of(size_of::<u32>())
    {
        return None;
    }

    Some(MnImageLayout {
        image_offset: size_of::<MnImageHeader>() + relocation_size,
        got_start,
    })
}

pub fn relocate_mn(header: &[u8], image: &mut [u8], got_start: usize, size: u64) -> Result<()> {
    const DESCRIPTOR_RELOCATIONS: [usize; 8] = [
        offset_of!(MnImageDescriptor, ptr_class_table),
        offset_of!(MnImageDescriptor, ptr_bss_data),
        offset_of!(MnImageDescriptor, ptr_runtime_strings),
        offset_of!(MnImageDescriptor, ptr_symbols),
        offset_of!(MnImageDescriptor, ptr_dispatch),
        offset_of!(MnImageDescriptor, ptr_got_start),
        offset_of!(MnImageDescriptor, ptr_got_end),
        offset_of!(MnImageDescriptor, fn_entry),
    ];
    let (body, got) = image.split_at_mut(got_start);
    let mut locations = BTreeSet::new();
    for word in header[size_of::<MnImageHeader>()..].as_chunks::<{ size_of::<u32>() }>().0 {
        let offset = u32::from_le_bytes(*word) as usize;
        if !offset.is_multiple_of(size_of::<u32>()) || !locations.insert(offset) {
            return Err(WieError::FatalError(format!("Invalid KTF relocation location {offset:#x}")));
        }
        let Some(word) = body.get_mut(offset..).and_then(|tail| tail.first_chunk_mut()) else {
            return Err(WieError::FatalError(format!("Invalid KTF relocation location {offset:#x}")));
        };
        relocate_word(word, size)?;
    }
    if !DESCRIPTOR_RELOCATIONS.iter().all(|offset| locations.contains(offset)) {
        return Err(WieError::FatalError("Missing KTF MN descriptor relocation".into()));
    }

    for word in got.as_chunks_mut::<{ size_of::<u32>() }>().0 {
        if u32::from_le_bytes(*word) != 0 {
            relocate_word(word, size)?;
        }
    }
    Ok(())
}

fn relocate_word(word: &mut [u8; size_of::<u32>()], image_size: u64) -> Result<()> {
    let value = u32::from_le_bytes(*word);
    let address = IMAGE_BASE
        .checked_add(value)
        .filter(|_| u64::from(value) <= image_size)
        .ok_or_else(|| WieError::FatalError(format!("Invalid KTF relocation target {value:#x}")))?;
    *word = address.to_le_bytes();
    Ok(())
}

pub async fn load_mn(core: &mut ArmCore, system: &System, jvm: &Jvm, header: &[u8]) -> Result<()> {
    let image: MnImageDescriptor = read_generic(core, IMAGE_BASE)?;
    set_mn_thread_context_slot(core, IMAGE_BASE + offset_of!(MnImageDescriptor, marker1) as u32)?;
    tracing::debug!("Loaded MN image at {IMAGE_BASE:#x}, entry {:#x}", image.fn_entry);
    register_wipic_svc_handler(core, system, jvm)?;
    let ptr_wipic_table = get_mn_wipic_interface(core)?;
    set_mn_wipic_table(core, ptr_wipic_table)?;
    let ptr_platform = install_mn_platform(core, jvm, image.ptr_dispatch)?;
    let result = core.run_function::<u32>(image.fn_entry, &[ptr_platform]).await?;
    if result != 0 {
        return Err(WieError::FatalError(format!("MN entry failed with code {result:#x}")));
    }
    link_classes(core, jvm, image).await?;
    link_string_literals(core, jvm, image, &header[size_of::<MnImageHeader>()..]).await
}
