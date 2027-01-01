use alloc::{borrow::Cow, boxed::Box, collections::BTreeMap, format, string::String, vec::Vec};
use core::{mem::size_of, str};

use bytemuck::{Pod, Zeroable, pod_read_unaligned};
use encoding_rs::{EUC_KR, UTF_16LE};

use wie_backend::{
    Options, Platform,
    canvas::{decode_image, encode_png},
};
use wie_util::{Result, WieError};

use crate::BrewEmulator;

const RESTYPE_STRING: u16 = 1;
const RESTYPE_IMAGE: u16 = 6;
const RESTYPE_BINARY: u16 = 0x5000;
const IDB_MIF_APPLETS: u16 = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ResourceHeader {
    signature: [u16; 3],
    runs: u16,
    index: u32,
    index_size: u32,
    offsets: u32,
    resources: u32,
    payload: u32,
    payload_size: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ResourceRun {
    kind: u16,
    first_id: u16,
    count_minus_one: u16,
    first_slot: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct AppletInfo {
    class_id: u32,
    pub mif_pointer: u32,
    id_base: u16,
    reserved: [u16; 4],
    flags: u16,
}

pub struct ResourceFile<'a> {
    index: &'a [[u8; size_of::<ResourceRun>()]],
    offsets: &'a [[u8; size_of::<u32>()]],
    bytes: &'a [u8],
}

impl<'a> ResourceFile<'a> {
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        let header: ResourceHeader = pod_read_unaligned(bytes.get(..size_of::<ResourceHeader>())?);
        let index = u32::from_le(header.index) as usize;
        let offsets = u32::from_le(header.offsets) as usize;
        let payload = u32::from_le(header.payload) as usize;
        let end = payload.checked_add(u32::from_le(header.payload_size) as usize)?;
        if header.signature.map(u16::from_le) != [17, 1, 1]
            || index != size_of::<ResourceHeader>()
            || offsets.checked_sub(index)? != u32::from_le(header.index_size) as usize
            || end > bytes.len()
        {
            return None;
        }
        let (index, tail) = bytes.get(index..offsets)?.as_chunks();
        if !tail.is_empty() || index.len() != u16::from_le(header.runs) as usize {
            return None;
        }
        let (offsets, tail) = bytes.get(offsets..payload)?.as_chunks();
        if !tail.is_empty()
            || offsets.len().checked_sub(1)? != u32::from_le(header.resources) as usize
            || u32::from_le_bytes(*offsets.first()?) as usize != payload
            || u32::from_le_bytes(*offsets.last()?) as usize != end
        {
            return None;
        }
        Some(Self {
            index,
            offsets,
            bytes: &bytes[..end],
        })
    }

    pub fn get(&self, kind: u16, id: u16) -> Option<&'a [u8]> {
        for entry in self.index {
            let run: ResourceRun = pod_read_unaligned(entry);
            if u16::from_le(run.kind) == kind
                && let Some(delta) = id.checked_sub(u16::from_le(run.first_id))
                && delta <= u16::from_le(run.count_minus_one)
            {
                let slot = usize::from(u16::from_le(run.first_slot)) + usize::from(delta);
                let start = u32::from_le_bytes(*self.offsets.get(slot)?) as usize;
                let end = u32::from_le_bytes(*self.offsets.get(slot + 1)?) as usize;
                if start < u32::from_le_bytes(*self.offsets.first()?) as usize {
                    return None;
                }
                return self.bytes.get(start..end);
            }
        }
        None
    }

    pub fn string(&self, id: u16) -> Option<Cow<'a, str>> {
        let data = self.get(RESTYPE_STRING, id)?;
        if let Some(data) = data.strip_prefix(&[0xff, 0xfe]) {
            return Some(UTF_16LE.decode_without_bom_handling(data).0);
        }
        let data = data.strip_prefix(&[0xfe, 0xfe]).unwrap_or(data);
        Some(EUC_KR.decode_without_bom_handling(data).0)
    }

    pub fn media(&self, id: u16) -> Option<(&'a str, &'a [u8])> {
        let data = self.get(RESTYPE_IMAGE, id)?;
        let prefix_len = usize::from(u16::from_le_bytes(*data.first_chunk()?));
        let (prefix, body) = data.split_at_checked(prefix_len)?;
        let name = prefix.get(size_of::<u16>()..)?;
        let nul = name.iter().position(|&byte| byte == 0)?;
        Some((str::from_utf8(&name[..nul]).ok()?, body))
    }
}

pub struct BrewArchive {
    pub class_id: u32,
    pub aid: String,
    pub pid: String,
    pub module: Vec<u8>,
    pub files: BTreeMap<String, Vec<u8>>,
    pub mif_name: String,
    pub info: AppletInfo,
}

fn manifest_id(path: &str) -> Option<&str> {
    let (id, extension) = path.rsplit_once('.')?;
    (extension.eq_ignore_ascii_case("mif") && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

struct Manifest<'a> {
    name: &'a str,
    module_name: &'a str,
    resources: ResourceFile<'a>,
    info: AppletInfo,
    title: Cow<'a, str>,
}

impl<'a> Manifest<'a> {
    fn parse(files: &'a BTreeMap<String, Vec<u8>>) -> Result<Self> {
        let mut applet = None;
        let mut extension_ids = Vec::new();
        for (name, bytes) in files {
            let Some(id) = manifest_id(name) else {
                continue;
            };
            let resources = ResourceFile::parse(bytes).ok_or_else(|| WieError::FatalError("Invalid BREW MIF resource table".into()))?;
            let Some(record) = resources.get(RESTYPE_BINARY, IDB_MIF_APPLETS) else {
                extension_ids.push(id);
                continue;
            };
            if applet.replace((name, resources, record)).is_some() {
                return Err(WieError::FatalError("Expected one BREW applet MIF".into()));
            }
        }
        let (name, resources, record) = applet.ok_or_else(|| WieError::FatalError("Missing BREW applet MIF".into()))?;
        if record.len() != size_of::<AppletInfo>() {
            return Err(WieError::FatalError("Expected one applet in BREW MIF".into()));
        }
        let info: AppletInfo = pod_read_unaligned(record);
        let title = resources
            .string(u16::from_le(info.id_base))
            .ok_or_else(|| WieError::FatalError("Missing BREW applet title".into()))?;
        Ok(Self {
            name,
            module_name: module_name(files, &extension_ids)?,
            resources,
            info,
            title,
        })
    }

    fn pid(&self) -> String {
        format!("brew-{:08x}", u32::from_le(self.info.class_id))
    }
}

fn module_name<'a>(files: &'a BTreeMap<String, Vec<u8>>, extension_ids: &[&str]) -> Result<&'a str> {
    let mut modules = files.keys().filter(|name| {
        let in_extension = name.split_once('/').is_some_and(|(directory, _)| extension_ids.contains(&directory));
        name.to_ascii_lowercase().ends_with(".mod") && !in_extension
    });
    let name = modules.next().ok_or_else(|| WieError::FatalError("Missing BREW module".into()))?;
    if modules.next().is_some() {
        return Err(WieError::FatalError("Expected one BREW module".into()));
    }
    Ok(name)
}

impl BrewEmulator {
    pub fn loadable_archive(files: &BTreeMap<String, Vec<u8>>) -> bool {
        Manifest::parse(files).is_ok()
    }

    pub fn archive_id(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        Some(Manifest::parse(files).ok()?.pid())
    }

    pub fn archive_title(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        Some(Manifest::parse(files).ok()?.title.into_owned())
    }

    pub fn archive_icon(files: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
        let manifest = Manifest::parse(files).ok()?;
        // MIFs can supply just the thumbnail and the larger app image.
        [1, 3, 2].iter().find_map(|offset| {
            let (_, body) = manifest.resources.media(u16::from_le(manifest.info.id_base).checked_add(*offset)?)?;
            let image = decode_image(body).ok()?;
            encode_png(&*image).ok()
        })
    }

    pub fn from_archive(
        platform: Box<dyn Platform>,
        mut files: BTreeMap<String, Vec<u8>>,
        additional_archives: Vec<BTreeMap<String, Vec<u8>>>,
        options: Options,
    ) -> Result<Self> {
        let manifest = Manifest::parse(&files)?;
        let pid = manifest.pid();
        let info = manifest.info;
        let mif_name = String::from(manifest.name);
        let module_name = String::from(manifest.module_name);
        let module = files
            .remove(&module_name)
            .ok_or_else(|| WieError::FatalError("Missing BREW module".into()))?;
        if let Some((directory, _)) = module_name.rsplit_once('/') {
            let prefix = format!("{directory}/");
            files = files
                .into_iter()
                .map(|(name, data)| {
                    let name = name.strip_prefix(&prefix).map(String::from).unwrap_or(name);
                    (name, data)
                })
                .collect();
        }
        let aid = mif_name[..mif_name.len() - ".mif".len()].into();
        Self::new(
            platform,
            BrewArchive {
                class_id: u32::from_le(info.class_id),
                aid,
                pid,
                module,
                files,
                mif_name,
                info,
            },
            additional_archives,
            options,
        )
    }
}
