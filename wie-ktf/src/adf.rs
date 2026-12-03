use core::mem::{offset_of, size_of};

use alloc::{
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec::Vec,
};

use bytemuck::pod_read_unaligned;
use encoding_rs::EUC_KR;

use wipi_types::ktf::mn::{MN_IMAGE_MARKER, MnImageDescriptor, MnImageHeader};

use wie_backend::extract_zip;
use wie_core_arm::ArmCore;
use wie_util::{Result, WieError};

use crate::emulator::IMAGE_BASE;

const SELF_RELOCATING_SIGNATURE: [u8; 12] = [0x04, 0xe0, 0xc0, 0x46, 0x24, 0x02, 0x04, 0x20, 0x01, 0x00, 0x02, 0x00];

pub struct KtfAdf {
    pub name: String,
    pub aid: String,
    pub pid: String,
    pub mclass: String,
    pub display_size: Option<(u32, u32)>,
    pub slvl: Option<String>,
}

impl KtfAdf {
    pub fn parse(data: &[u8]) -> Self {
        let mut name = String::new();
        let mut aid = String::new();
        let mut pid = String::new();
        let mut mclass = String::new();
        let mut display_size = None;
        let mut slvl = None;

        let mut lines = data.split(|x| *x == b'\n');

        for line in &mut lines {
            if line.starts_with(b"Name:") {
                name = EUC_KR.decode(&line[5..]).0.trim().to_string();
            } else if line.starts_with(b"AID:") {
                aid = String::from_utf8_lossy(&line[4..]).trim().into();
            } else if line.starts_with(b"PID:") {
                pid = String::from_utf8_lossy(&line[4..]).trim().into();
            } else if line.starts_with(b"MClass:") {
                mclass = String::from_utf8_lossy(&line[7..]).trim().into();
            } else if line.starts_with(b"DisplaySize:") {
                display_size = parse_display_size(&line[12..]);
            } else if line.starts_with(b"SLvl:") {
                slvl = Some(String::from_utf8_lossy(&line[5..]).trim().into());
            }
        }

        Self {
            name,
            aid,
            pid,
            mclass,
            display_size,
            slvl,
        }
    }
}

fn parse_display_size(data: &[u8]) -> Option<(u32, u32)> {
    let value = core::str::from_utf8(data).ok()?.trim();
    let separator = value.find(['*', 'x', 'X'])?;
    let width: u32 = value[..separator].trim().parse().ok()?;
    let height: u32 = value[separator + 1..].trim().parse().ok()?;

    (width > 0 && height > 0).then_some((width, height))
}

pub fn find_client_bin(jar: &[u8]) -> Result<(String, Vec<u8>)> {
    let files: BTreeMap<String, Vec<u8>> = extract_zip(jar)?;

    files
        .into_iter()
        .find(|(name, _)| name.starts_with("client.bin"))
        .ok_or_else(|| WieError::FatalError("client.bin* not found in jar".to_string()))
}

fn parse_bss_size(filename: &str) -> Result<u32> {
    filename
        .strip_prefix("client.bin")
        .ok_or_else(|| WieError::FatalError(format!("Filename does not start with 'client.bin': {filename}")))?
        .parse::<u32>()
        .map_err(|e| WieError::FatalError(format!("Invalid bss_size in filename {filename}: {e}")))
}

pub enum ClientBin<'a> {
    SelfRelocating {
        data: &'a [u8],
        bss_size: u32,
    },
    Mn {
        data: &'a [u8],
        bss_size: u32,
        relocations: &'a [u8],
        got_start: usize,
    },
}

impl<'a> ClientBin<'a> {
    pub fn parse(filename: &str, data: &'a [u8]) -> Result<Self> {
        let bss_size = parse_bss_size(filename)?;
        if data.starts_with(&SELF_RELOCATING_SIGNATURE) {
            return Ok(Self::SelfRelocating { data, bss_size });
        }

        Self::parse_mn(data, bss_size).ok_or_else(|| WieError::FatalError("Unsupported KTF client.bin format".into()))
    }

    fn parse_mn(data: &'a [u8], bss_size: u32) -> Option<Self> {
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
        let (header, payload) = data.split_at_checked(size_of::<MnImageHeader>())?;
        let header: MnImageHeader = pod_read_unaligned(header);
        if u32::from_le(header.bss_size) != bss_size {
            return None;
        }
        let count = u32::from_le(header.relocation_count) as usize;
        let (relocations, image) = payload.split_at_checked(count.checked_mul(size_of::<u32>())?)?;
        if count < DESCRIPTOR_RELOCATIONS.len()
            || !relocations
                .as_chunks::<{ size_of::<u32>() }>()
                .0
                .iter()
                .zip(DESCRIPTOR_RELOCATIONS)
                .all(|(word, offset)| u32::from_le(pod_read_unaligned(word)) as usize == offset)
        {
            return None;
        }

        let descriptor: MnImageDescriptor = pod_read_unaligned(image.get(..size_of::<MnImageDescriptor>())?);
        let got_start = u32::from_le(descriptor.ptr_got_start) as usize;
        let entry = (u32::from_le(descriptor.fn_entry) & !1) as usize;
        if u32::from_le(descriptor.marker1) != MN_IMAGE_MARKER
            || u32::from_le(descriptor.marker2) != MN_IMAGE_MARKER
            || u32::from_le(descriptor.ptr_got_end) as usize != image.len()
            || !got_start.is_multiple_of(size_of::<u32>())
            || !image.len().is_multiple_of(size_of::<u32>())
            || !(size_of::<MnImageDescriptor>()..got_start).contains(&entry)
            || got_start > image.len()
        {
            return None;
        }

        u32::try_from(image.len()).ok()?.checked_add(bss_size)?.checked_add(IMAGE_BASE)?;

        Some(Self::Mn {
            data: image,
            bss_size,
            relocations,
            got_start,
        })
    }

    pub fn map(&self, core: &mut ArmCore) -> Result<usize> {
        match *self {
            Self::SelfRelocating { data, bss_size } => {
                let size = data.len() + bss_size as usize;
                core.load(data, IMAGE_BASE, size)?;
                Ok(size)
            }
            Self::Mn {
                data,
                bss_size,
                relocations,
                got_start,
            } => {
                let mut image = data.to_vec();
                let size = data.len() + bss_size as usize;
                let mut next_offset = 0;
                for word in relocations.as_chunks::<{ size_of::<u32>() }>().0 {
                    let offset = u32::from_le(pod_read_unaligned(word)) as usize;
                    if !offset.is_multiple_of(size_of::<u32>()) || !(next_offset..got_start).contains(&offset) {
                        return Err(WieError::FatalError(format!("Invalid KTF relocation location {offset:#x}")));
                    }
                    next_offset = offset + size_of::<u32>();
                    relocate_word(&mut image[offset..next_offset], size)?;
                }
                // The first three GOT slots are reserved and can remain null.
                for word in image[got_start..].as_chunks_mut::<{ size_of::<u32>() }>().0 {
                    if u32::from_le(pod_read_unaligned(word)) != 0 {
                        relocate_word(word, size)?;
                    }
                }
                core.load(&image, IMAGE_BASE, size)?;
                Ok(size)
            }
        }
    }
}

fn relocate_word(word: &mut [u8], image_size: usize) -> Result<()> {
    let value = u32::from_le(pod_read_unaligned(word));
    let address = IMAGE_BASE
        .checked_add(value)
        .filter(|_| (value as usize) <= image_size)
        .ok_or_else(|| WieError::FatalError(format!("Invalid KTF relocation target {value:#x}")))?;
    word.copy_from_slice(&address.to_le_bytes());
    Ok(())
}

pub fn archive_entries(files: &BTreeMap<String, Vec<u8>>) -> impl Iterator<Item = (&str, &Vec<u8>)> {
    files.iter().map(|(path, data)| {
        let path = path.strip_prefix("P/").or_else(|| path.strip_prefix("p/")).unwrap_or(path);
        (path, data)
    })
}

pub fn archive_file<'a>(files: &'a BTreeMap<String, Vec<u8>>, name: &str) -> Option<&'a Vec<u8>> {
    archive_entries(files).find(|(path, _)| *path == name).map(|(_, data)| data)
}

#[cfg(test)]
mod tests {
    use super::{KtfAdf, parse_bss_size};

    #[test]
    fn parse_adf_full() {
        let data =
            b"Name:\xc2\xa5\xbf\xe4\xc2\xa5\xbf\xe4\xc5\xb8\xc0\xcc\xc4\xef2\nAID:foo\nPID:bar\nMClass:baz\nDisplaySize:176*220\nSLvl:00142FBC\n";
        let adf = KtfAdf::parse(data);
        assert_eq!(adf.name, "짜요짜요타이쿤2");
        assert_eq!(adf.aid, "foo");
        assert_eq!(adf.pid, "bar");
        assert_eq!(adf.mclass, "baz");
        assert_eq!(adf.display_size, Some((176, 220)));
        assert_eq!(adf.slvl.as_deref(), Some("00142FBC"));
    }

    #[test]
    fn parse_adf_crlf() {
        let data = b"AID:foo\r\nPID:bar\r\nMClass:baz\r\nDisplaySize:176*220\r\n";
        let adf = KtfAdf::parse(data);
        assert_eq!(adf.aid, "foo");
        assert_eq!(adf.pid, "bar");
        assert_eq!(adf.mclass, "baz");
        assert_eq!(adf.display_size, Some((176, 220)));
    }

    #[test]
    fn parse_adf_display_size_variants() {
        assert_eq!(KtfAdf::parse(b"DisplaySize: 176 x 220\r\n").display_size, Some((176, 220)));
        assert_eq!(KtfAdf::parse(b"DisplaySize:176X220\n").display_size, Some((176, 220)));
    }

    #[test]
    fn parse_bss_size_ok() {
        assert_eq!(parse_bss_size("client.bin12345").unwrap(), 12345);
        assert_eq!(parse_bss_size("client.bin0").unwrap(), 0);
    }
}
