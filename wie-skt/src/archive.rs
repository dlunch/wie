use alloc::{borrow::Cow, collections::BTreeMap, format, string::String, vec::Vec};
use core::mem::size_of;

use bytemuck::{Pod, Zeroable, pod_read_unaligned};
use encoding_rs::EUC_KR;

use wie_util::{Result, WieError};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WmrHeader {
    magic: u32,
    resource_size: u32,
    icon_index: u32,
    icon_size: u32,
}

pub fn wmr_icon(bytes: &[u8]) -> Option<&[u8]> {
    let (header, data) = bytes.split_at_checked(size_of::<WmrHeader>())?;
    let header: WmrHeader = pod_read_unaligned(header);
    if u32::from_le(header.magic) != 0xface_dead {
        return None;
    }
    let icon = data.get(..u32::from_le(header.icon_size) as usize)?;
    icon.starts_with(b"BM").then_some(icon)
}

// Registry records encode strings with a byte count, without padding.
fn read_counted_string<'a>(input: &mut &'a [u8]) -> &'a [u8] {
    let (len, data) = input.split_at(size_of::<u32>());
    let (value, rest) = data.split_at(u32::from_le(pod_read_unaligned(len)) as usize);
    *input = rest;
    value
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RegistryHeader {
    count: u32,
    attributes: u32,
    reserved: u32,
}

fn registry_title(mut input: &[u8]) -> Cow<'_, str> {
    input = &input[size_of::<RegistryHeader>()..];
    read_counted_string(&mut input); // Entry kind
    read_counted_string(&mut input); // Program ID
    read_counted_string(&mut input); // Media type
    read_counted_string(&mut input);
    input = &input[size_of::<u32>()..];
    let (title, _) = EUC_KR.decode_without_bom_handling(read_counted_string(&mut input));
    title
}

/// Header of a `.mob` file, which holds a registry record followed by an installation descriptor.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MobHeader {
    registry_size: u32,
    descriptor_size: u32,
    reserved: u32,
}

pub struct SktNativeArchive<'a> {
    pub pid: &'a str,
    pub title: Option<Cow<'a, str>>,
    pub daf: &'a [u8],
    pub icon: Option<&'a [u8]>,
}

impl<'a> SktNativeArchive<'a> {
    pub fn parse(files: &'a BTreeMap<String, Vec<u8>>) -> Result<Self> {
        let mut dafs = files.iter().filter_map(|(name, data)| Some((name.strip_suffix(".daf")?, data)));
        let (stem, daf) = dafs.next().ok_or_else(|| WieError::FatalError("Missing SKT DAF".into()))?;
        if dafs.next().is_some() {
            return Err(WieError::FatalError("Expected one SKT DAF application".into()));
        }
        // Package files are named after the program ID, while the download URL in the `.mod` descriptor can name another one.
        let (directory, pid) = stem.split_at(stem.rfind('/').map_or(0, |slash| slash + 1));
        let registry = files.get(&format!("{directory}registry.dat")).map(Vec::as_slice).or_else(|| {
            let mob = files.get(&format!("{stem}.mob"))?;
            Some(&mob[size_of::<MobHeader>()..])
        });
        let title = registry.map(registry_title);
        let icon = files.get(&format!("{stem}.wmr")).and_then(|wmr| wmr_icon(wmr));
        Ok(Self { pid, title, daf, icon })
    }
}
