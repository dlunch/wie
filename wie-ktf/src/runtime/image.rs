use alloc::{format, vec::Vec};

use wie_core_arm::ArmCore;
use wie_util::{Result, WieError};

use crate::emulator::IMAGE_BASE;

use super::java::{
    jvm_support::CLASS_AREA_BASE,
    mn::loader::{MnImageLayout, probe_mn, relocate_mn},
};

const SELF_RELOCATING_SIGNATURE: [u8; 12] = [0x04, 0xe0, 0xc0, 0x46, 0x24, 0x02, 0x04, 0x20, 0x01, 0x00, 0x02, 0x00];

fn parse_bss_size(filename: &str) -> Result<u32> {
    filename
        .strip_prefix("client.bin")
        .ok_or_else(|| WieError::FatalError(format!("Filename does not start with 'client.bin': {filename}")))?
        .parse::<u32>()
        .map_err(|e| WieError::FatalError(format!("Invalid bss_size in filename {filename}: {e}")))
}

#[derive(Clone, Copy)]
pub enum ClientBinLayout {
    SelfRelocating,
    Mn,
}

pub struct ClientBin {
    pub data: Vec<u8>,
    pub bss_size: u32,
    pub mn: Option<MnImageLayout>,
}

impl ClientBin {
    pub fn probe(filename: &str, data: &[u8]) -> Result<ClientBinLayout> {
        let (_, mn) = Self::probe_layout(filename, data)?;
        Ok(if mn.is_some() {
            ClientBinLayout::Mn
        } else {
            ClientBinLayout::SelfRelocating
        })
    }

    pub fn parse(filename: &str, data: Vec<u8>) -> Result<Self> {
        let (bss_size, mn) = Self::probe_layout(filename, &data)?;
        Ok(Self { data, bss_size, mn })
    }

    fn probe_layout(filename: &str, data: &[u8]) -> Result<(u32, Option<MnImageLayout>)> {
        let bss_size = parse_bss_size(filename)?;
        if data.starts_with(&SELF_RELOCATING_SIGNATURE) {
            return Ok((bss_size, None));
        }

        let layout = probe_mn(data, bss_size).ok_or_else(|| WieError::FatalError("Unsupported KTF client.bin format".into()))?;
        Ok((bss_size, Some(layout)))
    }
}

pub fn map_client_bin(core: &mut ArmCore, binary: &mut ClientBin) -> Result<usize> {
    let image_offset = binary.mn.as_ref().map_or(0, |layout| layout.image_offset);
    let (header, image) = binary.data.split_at_mut(image_offset);
    let size = image.len() as u64 + u64::from(binary.bss_size);
    if size > u64::from(CLASS_AREA_BASE - IMAGE_BASE) {
        return Err(WieError::FatalError("KTF native image overlaps the JVM class area".into()));
    }

    if let Some(layout) = &binary.mn {
        relocate_mn(header, image, layout.got_start, size)?;
    }

    core.load(image, IMAGE_BASE, size as usize)?;
    Ok(size as usize)
}

#[cfg(test)]
mod tests {
    use super::parse_bss_size;

    #[test]
    fn parse_bss_size_ok() {
        assert_eq!(parse_bss_size("client.bin12345").unwrap(), 12345);
        assert_eq!(parse_bss_size("client.bin0").unwrap(), 0);
    }
}
