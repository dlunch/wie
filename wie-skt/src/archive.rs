use alloc::{borrow::Cow, collections::BTreeMap, format, string::String, vec::Vec};
use core::{mem::size_of, str};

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

// Both the installation descriptor and the registry encode strings with a byte count, without padding.
fn read_counted_string<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (len, data) = input.split_first_chunk()?;
    let (value, rest) = data.split_at_checked(u32::from_le_bytes(*len) as usize)?;
    *input = rest;
    Some(value)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RegistryHeader {
    count: u32,
    attributes: u32,
    reserved: u32,
}

fn parse_registration(mut input: &[u8]) -> Option<(&str, Cow<'_, str>)> {
    let (header, rest) = input.split_at_checked(size_of::<RegistryHeader>())?;
    let header: RegistryHeader = pod_read_unaligned(header);
    input = rest;
    if u32::from_le(header.count) != 1 || read_counted_string(&mut input)? != b"CONTENT" {
        return None;
    }
    let pid = str::from_utf8(read_counted_string(&mut input)?).ok()?;
    if read_counted_string(&mut input)? != b"application/x-wipi-app" {
        return None;
    }
    read_counted_string(&mut input)?;
    let (count, rest) = input.split_first_chunk()?;
    if u32::from_le_bytes(*count) == 0 {
        return None;
    }
    input = rest;
    let (title, _) = EUC_KR.decode_without_bom_handling(read_counted_string(&mut input)?);
    Some((pid, title))
}

fn parse_download_url(mut input: &[u8]) -> Option<&str> {
    let (flags, rest) = input.split_first_chunk()?;
    input = rest;
    match u32::from_le_bytes(*flags) {
        0 => {}
        0x10000 => {
            read_counted_string(&mut input)?;
            read_counted_string(&mut input)?;
        }
        _ => return None,
    }
    // The four fixed words precede the descriptor's timestamp and length-prefixed media fields.
    input = input.get(size_of::<[u32; 4]>()..)?;
    read_counted_string(&mut input)?;
    if read_counted_string(&mut input)? != b"application/x-wipi-app" || read_counted_string(&mut input)? != b"daf" {
        return None;
    }
    read_counted_string(&mut input)?; // Version
    input = input.get(size_of::<[u32; 3]>()..)?;
    read_counted_string(&mut input)?; // Descriptor URL
    str::from_utf8(read_counted_string(&mut input)?).ok()
}

pub struct SktNativeArchive<'a> {
    pub pid: &'a str,
    pub title: Option<Cow<'a, str>>,
    pub image: &'a [u8],
    pub icon: Option<&'a [u8]>,
}

impl<'a> SktNativeArchive<'a> {
    pub fn parse(files: &'a BTreeMap<String, Vec<u8>>) -> Result<Self> {
        let mut images = files.iter().filter_map(|(name, data)| Some((name.strip_suffix(".daf")?, data)));
        let (stem, image) = images.next().ok_or_else(|| WieError::FatalError("Missing SKT DAF".into()))?;
        if images.next().is_some() {
            return Err(WieError::FatalError("Expected one SKT DAF application".into()));
        }
        let descriptor = files
            .get(&format!("{stem}.mod"))
            .ok_or_else(|| WieError::FatalError("Missing SKT DAF descriptor".into()))?;
        let url = parse_download_url(descriptor).ok_or_else(|| WieError::FatalError("Invalid SKT DAF descriptor".into()))?;
        let registry_name = stem
            .rsplit_once('/')
            .map_or_else(|| String::from("registry.dat"), |(dir, _)| format!("{dir}/registry.dat"));
        let (pid, title) = if let Some(registry) = files.get(&registry_name) {
            let (pid, title) = parse_registration(registry).ok_or_else(|| WieError::FatalError("Invalid SKT content registry".into()))?;
            (pid, Some(title))
        } else {
            // Retail SKT download URLs carry the program name in the SMF filename.
            let path = url.split_once('?').map_or(url, |(path, _)| path);
            let name = path
                .rsplit('/')
                .next()
                .and_then(|name| name.strip_suffix(".smf"))
                .ok_or_else(|| WieError::FatalError("Missing SKT download program name".into()))?;
            (name, None)
        };
        if pid.len() != 10 || !pid.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(WieError::FatalError("Invalid SKT program name".into()));
        }
        let icon = files.get(&format!("{stem}.wmr")).and_then(|wmr| wmr_icon(wmr));
        Ok(Self { pid, title, image, icon })
    }
}
