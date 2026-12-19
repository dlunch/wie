use alloc::{string::String, vec::Vec};
use core::mem::size_of;

use bytemuck::{Pod, Zeroable, pod_read_unaligned};

use wie_backend::System;
use wie_core_arm::ArmCore;
use wie_util::{ByteWrite, Result};

// DAF links text at zero and writable data at 0x01001000. Move both by the
// same amount so that the null page stays unmapped and relative references hold.
pub const CODE_BASE: u32 = 0x100000;
const DATA_BASE: u32 = CODE_BASE + 0x01001000;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct CletFunctions {
    pub start_clet: u32,
    pub destroy_clet: u32,
    pub pause_clet: u32,
    pub resume_clet: u32,
    pub paint_clet: u32,
    pub handle_clet_event: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DafHeader {
    image_id: u32,
    reserved: u32,
    header_size: u32,
    version: u32,
    revision: u32,
    reserved_words: [u32; 2],
    code_size: u32,
    data_size: u32,
    bss_size: u32,
    relocation_size: u32,
    extra_size: u32,
    resource_size: u32,
    flags: u32,
    functions: CletFunctions,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RelocationHeader {
    code_stream_size: u32,
    data_stream_size: u32,
}

fn relocate(section: &[u8], mut stream: &[u8]) -> Vec<u8> {
    let mut section = section.to_vec();
    let mut offset = 0usize;
    while let Some((&tag, rest)) = stream.split_first() {
        // Deltas are big-endian, with their width and target section in the first byte.
        let (mut delta, extra) = match tag & 0xb0 {
            0x00 | 0x10 => (usize::from(tag & 0x1f), 0),
            0x20 => (usize::from(tag & 0x0f), 1),
            0x30 => (usize::from(tag & 0x0f), 2),
            0x80 => (usize::from(tag & 0x0f), 3),
            _ => {
                tracing::warn!("Unknown SKT DAF relocation tag {tag:#x}");
                stream = rest;
                continue;
            }
        };
        let (low, rest) = rest.split_at(extra);
        stream = rest;
        for byte in low {
            delta = delta * 256 + usize::from(*byte);
        }
        offset += delta;
        if tag & 0x80 == 0 {
            let Some(word) = section.get_mut(offset..).and_then(|tail| tail.first_chunk_mut()) else {
                // Deltas only advance, and BSS has no linked words to rebase.
                tracing::warn!(
                    "SKT DAF relocation at {offset:#x} outside initialized section of size {:#x}",
                    section.len()
                );
                break;
            };
            *word = (u32::from_le_bytes(*word) + CODE_BASE).to_le_bytes();
        }
    }
    section
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ResourceDirectory {
    header_size: u32,
    locale_count: u32,
    locale_offset: u32,
    locale_name: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ResourceIndex {
    payload_offset: u32,
    reserved: u32,
    count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ResourceEntry {
    offset: u32,
    size: u32,
}

fn load_resources(system: &System, resources: &[u8]) {
    if resources.is_empty() {
        return;
    }
    let directory: ResourceDirectory = pod_read_unaligned(&resources[..size_of::<ResourceDirectory>()]);
    if u32::from_le(directory.locale_count) != 1 {
        tracing::warn!("SKT DAF has {} resource locales, loading the first", u32::from_le(directory.locale_count));
    }
    let locale = &resources[u32::from_le(directory.locale_offset) as usize..];
    let index: ResourceIndex = pod_read_unaligned(&locale[..size_of::<ResourceIndex>()]);
    let (directory, payload) = locale.split_at(u32::from_le(index.payload_offset) as usize);
    let table_size = u32::from_le(index.count) as usize * size_of::<ResourceEntry>();
    let (entries, names) = directory[size_of::<ResourceIndex>()..].split_at(table_size);
    let (entries, _) = entries.as_chunks::<{ size_of::<ResourceEntry>() }>();
    // The directory may reserve unused slots after the last named resource.
    let entries = entries
        .iter()
        .map(|entry| pod_read_unaligned::<ResourceEntry>(entry))
        .filter(|entry| entry.offset != 0 || entry.size != 0);
    for (entry, name) in entries.zip(names.split(|&byte| byte == 0)) {
        let name = String::from_utf8_lossy(name);
        let data = &payload[u32::from_le(entry.offset) as usize..][..u32::from_le(entry.size) as usize];
        system.filesystem().add_virtual(&name, data.to_vec());
    }
}

pub fn load(core: &mut ArmCore, system: &System, data: &[u8], api_root: u32) -> Result<CletFunctions> {
    // Some installations prepend a 32-byte envelope with its size in the first word.
    let data = if data.starts_with(&32u32.to_le_bytes()) { &data[32..] } else { data };
    let (header, sections) = data.split_at(size_of::<DafHeader>());
    let header: DafHeader = pod_read_unaligned(header);
    let (code, sections) = sections.split_at(u32::from_le(header.code_size) as usize);
    let (data, sections) = sections.split_at(u32::from_le(header.data_size) as usize);
    let (relocations, sections) = sections.split_at(u32::from_le(header.relocation_size) as usize);
    let resources = &sections[u32::from_le(header.extra_size) as usize..][..u32::from_le(header.resource_size) as usize];

    let (sizes, streams) = relocations.split_at(size_of::<RelocationHeader>());
    let sizes: RelocationHeader = pod_read_unaligned(sizes);
    let (code_stream, streams) = streams.split_at(u32::from_le(sizes.code_stream_size) as usize);
    let data_stream = &streams[..u32::from_le(sizes.data_stream_size) as usize];
    let code = relocate(code, code_stream);
    let mut data = relocate(data, data_stream);
    // The first writable word is a placeholder for the API root.
    data[..size_of::<u32>()].copy_from_slice(&api_root.to_le_bytes());

    let mut functions = header.functions;
    for entry in [
        &mut functions.start_clet,
        &mut functions.destroy_clet,
        &mut functions.pause_clet,
        &mut functions.resume_clet,
        &mut functions.paint_clet,
        &mut functions.handle_clet_event,
    ] {
        *entry = CODE_BASE + u32::from_le(*entry);
    }
    load_resources(system, resources);
    core.load(&code, CODE_BASE, code.len())?;
    core.map(DATA_BASE, u32::from_le(header.data_size) + u32::from_le(header.bss_size))?;
    core.write_bytes(DATA_BASE, &data)?;
    Ok(functions)
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, Options};

    use super::*;

    #[test]
    fn entry_reads_relocated_sections_and_api_root() -> Result<()> {
        // Load the RW base from a literal, dereference its pointer back into RO,
        // and add the installed API-root word and the first zero-initialized word.
        let instructions = [0x4903u16, 0x684a, 0x6812, 0x6808, 0x1880, 0x688a, 0x1880, 0x4770];
        let mut code: Vec<u8> = instructions.into_iter().flat_map(u16::to_le_bytes).collect();
        code.extend(0x01001000u32.to_le_bytes());
        code.extend(41u32.to_le_bytes());
        let data = [0xcafe_cafeu32.to_le_bytes(), 20u32.to_le_bytes()].concat();
        // The last data relocation falls on the first word of BSS.
        let relocations = [1u32.to_le_bytes().as_slice(), &2u32.to_le_bytes(), &[0x50, 0x04, 0x04]].concat();
        let header = DafHeader {
            header_size: size_of::<DafHeader>() as u32,
            code_size: code.len() as u32,
            data_size: data.len() as u32,
            bss_size: 4,
            relocation_size: relocations.len() as u32,
            functions: CletFunctions {
                start_clet: 1,
                ..CletFunctions::zeroed()
            },
            ..DafHeader::zeroed()
        };
        let daf = [bytemuck::bytes_of(&header), &code, &data, &relocations].concat();
        let system = System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner);
        let mut core = ArmCore::new(Options::default())?;
        let functions = load(&mut core, &system, &daf, 1)?;
        let result: u32 = core.run_function_sync(functions.start_clet, &[], |_, _| unreachable!())?;
        assert_eq!(result, 42);
        Ok(())
    }
}
