use alloc::{format, string::String, vec, vec::Vec};
use core::mem::size_of;

use bytemuck::{Pod, Zeroable, try_pod_read_unaligned};
use encoding_rs::EUC_KR;

use crate::vm::{Media, MediaPool};
use wie_util::{Result, WieError};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CommonHeader {
    version: u8,
    lcd_class: u8,
    image_type: u8,
    audio_type: u8,
    carrier_type: u8,
    app_type: u8,
    cpid: [u8; 2],
    id: [u8; 2],
    name: [u8; 16],
    compression: u8,
    agent_type: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GvmHeader {
    common: CommonHeader,
    entries: [[u8; 2]; 8],
    sections: [[u8; 2]; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Gvm2Header {
    base: GvmHeader,
    directory: [u8; 16],
    provider: [u8; 16],
    validity: [u8; 16],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GnexHeader {
    common: CommonHeader,
    entries: [[u8; 4]; 11],
    sections: [[u8; 4]; 4],
    link_functions: [u8; 4],
    validity: [u8; 2],
    direct_run: u8,
    attributes: [u8; 25],
    app_size: [u8; 4],
    verify_stamp: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GvmSymbol {
    variable: u8,
    dimension: u8,
    initialized: u8,
    reserved: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GnexSymbol {
    variable: u8,
    initialized: u8,
    dimension: [u8; 2],
    address: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GvmMedia {
    variable: u8,
    kind: u8,
    size: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GnexMedia {
    variable: u8,
    kind: u8,
    reserved: [u8; 2],
    size: [u8; 4],
    address: [u8; 4],
}

fn take<'a>(input: &mut &'a [u8], count: usize) -> Result<&'a [u8]> {
    let (value, rest) = input
        .split_at_checked(count)
        .ok_or_else(|| WieError::FatalError("Truncated SGS data".into()))?;
    *input = rest;
    Ok(value)
}

fn read<T: Pod>(input: &mut &[u8]) -> Result<T> {
    try_pod_read_unaligned(take(input, size_of::<T>())?).map_err(|_| WieError::FatalError("Invalid SGS record".into()))
}

pub struct Sgs<'a> {
    pub gnex: bool,
    pub lcd_class: u8,
    pub app_type: u8,
    pub direct_run: u8,
    pub agent_type: u8,
    pub code_base: usize,
    pub code: &'a [u8],
    pub entries: [usize; 11],
    pub sym_pool: usize,
    pub cells: Vec<i32>,
    pub symbols: Vec<usize>,
    pub media: MediaPool,
    pub files: Vec<(String, Vec<u8>)>,
}

struct Header<'a> {
    data: &'a [u8],
    common: CommonHeader,
    code_base: usize,
    sections: [usize; 4],
    end: usize,
    direct_run: u8,
    entries: [usize; 11],
}

impl<'a> Header<'a> {
    fn parse(mut data: &'a [u8]) -> Result<Self> {
        if data.starts_with(&[0x20, 0, 0, 0, 0, 0, 0, 0]) {
            take(&mut data, 0x20)?;
        }
        let common: CommonHeader = read(&mut &data[..])?;
        match common.version {
            1 | 2 => {}
            4 | 36 if common.compression == 0 => {}
            4 | 36 => return Err(WieError::Unimplemented(format!("SGS compression {}", common.compression))),
            ver => return Err(WieError::Unimplemented(format!("SGS player version {ver}"))),
        }
        let mut entries = [0; 11];
        let (code_base, sections, end, direct_run) = if matches!(common.version, 4 | 36) {
            let header: GnexHeader = read(&mut &data[..])?;
            entries = header.entries.map(|v| u32::from_le_bytes(v) as usize);
            (
                size_of::<GnexHeader>(),
                header.sections.map(|v| u32::from_le_bytes(v) as usize),
                u32::from_le_bytes(header.app_size) as usize,
                header.direct_run,
            )
        } else {
            let header: GvmHeader = read(&mut &data[..])?;
            entries[..header.entries.len()].copy_from_slice(&header.entries.map(|v| usize::from(u16::from_le_bytes(v))));
            let code_base = if common.version == 1 {
                size_of::<GvmHeader>()
            } else {
                size_of::<Gvm2Header>()
            };
            (code_base, header.sections.map(|v| usize::from(u16::from_le_bytes(v))), data.len(), 0)
        };
        let [sym_table, sym_pool, media_table, media_pool] = sections;
        if ![code_base, sym_table, sym_pool, media_table, media_pool, end, data.len()].is_sorted() {
            return Err(WieError::FatalError("Invalid SGS section bounds".into()));
        }
        if !(code_base..sym_table).contains(&entries[0]) {
            return Err(WieError::FatalError("SGS main entry outside code".into()));
        }
        Ok(Self {
            data,
            common,
            code_base,
            sections,
            end,
            direct_run,
            entries,
        })
    }
}

impl<'a> Sgs<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self> {
        let Header {
            data,
            common,
            code_base,
            sections,
            end,
            direct_run,
            entries,
        } = Header::parse(bytes)?;
        let [sym_table, sym_pool, media_table, media_pool] = sections;
        let gnex = matches!(common.version, 4 | 36);
        let code = &data[code_base..sym_table];
        let mut symbol_records = &data[sym_table..sym_pool];
        let mut values = &data[sym_pool..media_table];
        let mut media_records = &data[media_table..media_pool];
        let mut bodies = &data[media_pool..end];
        let pool = bodies;
        // Cell zero is the guest null reference. Every static and allocated address uses this same arena.
        let mut cells = vec![0];
        let mut symbols = Vec::new();
        while !symbol_records.is_empty() {
            symbols.push(cells.len());
            if gnex {
                let symbol: GnexSymbol = read(&mut symbol_records)?;
                let bytes = take(&mut values, usize::from(u16::from_le_bytes(symbol.dimension)) * 4)?;
                cells.extend(bytes.as_chunks::<4>().0.iter().map(|&v| i32::from_le_bytes(v)));
            } else {
                let symbol: GvmSymbol = read(&mut symbol_records)?;
                let dimension = usize::from(symbol.dimension);
                if symbol.initialized == 0 {
                    cells.resize(cells.len() + dimension, 0);
                } else {
                    let bytes = take(&mut values, dimension * 2)?;
                    cells.extend(bytes.as_chunks::<2>().0.iter().map(|&v| i32::from(i16::from_le_bytes(v))));
                }
            }
        }
        let required = if gnex { 20 } else { 16 };
        if symbols.len() < required
            || symbols[..required]
                .iter()
                .enumerate()
                .any(|(i, &base)| base == symbols.get(i + 1).copied().unwrap_or(cells.len()))
        {
            return Err(WieError::FatalError("SGS system symbols are missing".into()));
        }
        let mut media_entries = Vec::new();
        while !media_records.is_empty() {
            let (variable, size) = if gnex {
                let record: GnexMedia = read(&mut media_records)?;
                (record.variable, u32::from_le_bytes(record.size) as usize)
            } else {
                let record: GvmMedia = read(&mut media_records)?;
                (record.variable, usize::from(u16::from_le_bytes(record.size)))
            };
            let start = pool.len() - bodies.len();
            take(&mut bodies, size)?;
            media_entries.push(Media {
                extent: start..start + size,
                variable: variable != 0,
            });
        }
        if !values.is_empty() || !bodies.is_empty() {
            tracing::warn!(
                "SGS pools hold more than their tables describe: {} symbol bytes and {} media bytes ignored",
                values.len(),
                bodies.len()
            );
        }

        let mut files = Vec::new();
        let mut tail = &data[end..];
        if !tail.is_empty() && tail != [0xff] {
            let directory_size = u32::from_le_bytes(read(&mut tail)?) as usize;
            let count = u32::from_le_bytes(read(&mut tail)?);
            let mut directory = take(&mut tail, directory_size)?;
            let first_body = data.len() - tail.len();
            for _ in 0..count {
                let name_size = u32::from_le_bytes(read(&mut directory)?) as usize;
                let name = take(&mut directory, name_size)?
                    .strip_suffix(&[0])
                    .ok_or_else(|| WieError::FatalError("Unterminated SGS filename".into()))?;
                let offset = u32::from_le_bytes(read(&mut directory)?) as usize;
                let length = u32::from_le_bytes(read(&mut directory)?) as usize;
                let body = offset
                    .checked_sub(first_body)
                    .and_then(|offset| tail.get(offset..))
                    .and_then(|body| body.get(..length))
                    .ok_or_else(|| WieError::FatalError("Invalid SGS file extent".into()))?;
                files.push((EUC_KR.decode_without_bom_handling(name).0.into_owned(), body.to_vec()));
            }
            if !directory.is_empty() {
                return Err(WieError::FatalError("Invalid SGS file directory length".into()));
            }
        }
        Ok(Self {
            gnex,
            lcd_class: common.lcd_class,
            app_type: common.app_type,
            direct_run,
            agent_type: common.agent_type,
            code_base,
            code,
            entries,
            sym_pool,
            cells,
            symbols,
            media: MediaPool {
                entries: media_entries,
                bytes: pool[..pool.len() - bodies.len()].to_vec(),
            },
            files,
        })
    }

    pub fn screen(&self, size: Option<(u32, u32)>) -> Result<(i32, (u32, u32))> {
        // Each LCDCLASS bit denotes a range. Use one handset drawable per class,
        // preferring the SDK default (class 2) for multi-class packages.
        const DRAWABLES: [(u32, u32); 7] = [(96, 64), (120, 80), (128, 128), (176, 178), (176, 220), (240, 297), (320, 240)];
        if let Some((w, h)) = size {
            let class = match (w, h) {
                (_, ..80) => 0,
                (_, ..128) => 1,
                (_, ..176) => 2,
                (_, ..210) => 3,
                (..256, ..256) => 4,
                (..256, ..320) => 5,
                _ => 6,
            };
            Ok((class, (w, h)))
        } else {
            let class = [2, 0, 1, 3, 4, 5, 6]
                .into_iter()
                .find(|class| self.lcd_class & (1 << class) != 0)
                .ok_or_else(|| WieError::FatalError("Empty SGS LCD class mask".into()))?;
            Ok((class, DRAWABLES[class as usize]))
        }
    }

    pub fn id(data: &[u8]) -> Result<String> {
        let header = Header::parse(data)?.common;
        Ok(format!("gnex-{:05}{:05}", u16::from_le_bytes(header.cpid), u16::from_le_bytes(header.id)))
    }

    pub fn title(data: &[u8]) -> Result<String> {
        let header = Header::parse(data)?.common;
        let name = header.name.split(|&b| b == 0).next().unwrap_or_default();
        Ok(EUC_KR.decode_without_bom_handling(name).0.trim().into())
    }
}

#[cfg(test)]
mod tests {
    use bytemuck::{Zeroable, bytes_of};

    use super::{GvmHeader, Sgs};

    #[test]
    fn id_joins_the_padded_provider_and_application_numbers() {
        let code_base = size_of::<GvmHeader>() as u16;
        let mut header = GvmHeader::zeroed();
        header.common.version = 1;
        header.common.cpid = 34059u16.to_le_bytes();
        header.common.id = 33u16.to_le_bytes();
        header.entries[0] = code_base.to_le_bytes();
        header.sections = [(code_base + 1).to_le_bytes(); 4];
        let mut program = bytes_of(&header).to_vec();
        program.push(0xff);

        assert_eq!(Sgs::id(&program).unwrap(), "gnex-3405900033");
    }
}
