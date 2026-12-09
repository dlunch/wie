use alloc::{vec, vec::Vec};

use adler2::adler32_slice;

struct Bits<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl Bits<'_> {
    fn read(&mut self, width: usize) -> Option<usize> {
        let mut value = 0;
        for i in 0..width {
            let byte = self.bytes.get(self.position / 8)?;
            value |= (((byte >> (self.position % 8)) & 1) as usize) << i;
            self.position += 1;
        }
        Some(value)
    }
}

// Canonical codes of each length form a consecutive range, in symbol order (RFC 1951 §3.2.2).
struct Huffman {
    counts: [usize; 16],
    symbols: Vec<usize>,
}

impl Huffman {
    fn new(lengths: &[usize], allow_incomplete: bool) -> Option<Self> {
        let mut counts = [0; 16];
        let mut symbols = Vec::new();
        let mut available = 1usize;
        for (width, count) in counts.iter_mut().enumerate().skip(1) {
            for (symbol, &len) in lengths.iter().enumerate() {
                if len == width {
                    symbols.push(symbol);
                    *count += 1;
                }
            }
            available = (available * 2).checked_sub(*count)?;
        }
        // Literal and distance alphabets may have just one one-bit code, or no distance codes.
        if available != 0 && !(allow_incomplete && symbols.len() == counts[1] && symbols.len() <= 1) {
            return None;
        }
        Some(Self { counts, symbols })
    }

    fn symbol(&self, bits: &mut Bits) -> Option<usize> {
        let mut offset = 0;
        let mut code = 0;
        for &count in &self.counts[1..] {
            code = code * 2 + bits.read(1)?;
            if code < count {
                return Some(self.symbols[offset + code]);
            }
            code -= count;
            offset += count;
        }
        None
    }
}

pub struct Tables {
    literals: Huffman,
    distances: Huffman,
}

impl Tables {
    pub fn shared(data: &[u8]) -> Option<Self> {
        let mut bits = Bits { bytes: data, position: 0 };
        let literals = 257 + bits.read(5)?;
        let distances = 1 + bits.read(5)?;
        let codes = 4 + bits.read(4)?;
        if literals > 286 {
            return None;
        }
        let order = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
        let mut lengths = [0; 19];
        for &i in &order[..codes] {
            lengths[i] = bits.read(3)?;
        }
        let alphabet = Huffman::new(&lengths, false)?;
        let mut lengths = Vec::with_capacity(literals + distances);
        while lengths.len() < literals + distances {
            let (length, count) = match alphabet.symbol(&mut bits)? {
                n @ 0..=15 => (n, 1),
                16 => (*lengths.last()?, 3 + bits.read(2)?),
                17 => (0, 3 + bits.read(3)?),
                18 => (0, 11 + bits.read(7)?),
                _ => return None,
            };
            let end = lengths.len() + count;
            if end > literals + distances {
                return None;
            }
            lengths.resize(end, length);
        }
        // The observed encoders append a zero byte after the byte containing the last code.
        if lengths[256] == 0 || !matches!(&data[bits.position.div_ceil(8)..], [] | [0]) {
            return None;
        }
        Some(Self {
            literals: Huffman::new(&lengths[..literals], true)?,
            distances: Huffman::new(&lengths[literals..], true)?,
        })
    }

    fn fixed() -> Option<Self> {
        let mut lengths = [8; 288];
        lengths[144..256].fill(9);
        lengths[256..280].fill(7);
        Some(Self {
            literals: Huffman::new(&lengths, false)?,
            distances: Huffman::new(&[5; 32], false)?,
        })
    }

    fn decode_block(&self, bits: &mut Bits, output: &mut [u8], written: &mut usize, window: usize) -> Option<()> {
        const LENGTH_BASE: [usize; 29] = [
            3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258,
        ];
        const DISTANCE_BASE: [usize; 30] = [
            1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385,
            24577,
        ];
        loop {
            match self.literals.symbol(bits)? {
                literal @ 0..=255 => {
                    *output.get_mut(*written)? = literal as u8;
                    *written += 1;
                }
                256 => return Some(()),
                symbol @ 257..=285 => {
                    let code = symbol - 257;
                    let extra = if symbol == 285 { 0 } else { (code / 4).saturating_sub(1) };
                    let length = LENGTH_BASE[code] + bits.read(extra)?;
                    let code = self.distances.symbol(bits)?;
                    let distance = DISTANCE_BASE.get(code)? + bits.read((code / 2).saturating_sub(1))?;
                    let end = *written + length;
                    if end > output.len() || distance > *written || distance > window {
                        return None;
                    }
                    for i in *written..end {
                        output[i] = output[i - distance];
                    }
                    *written = end;
                }
                _ => return None,
            }
        }
    }

    pub fn inflate(&self, stream: &[u8], size: usize) -> Option<Vec<u8>> {
        let (&[cmf, flags], rest) = stream.split_first_chunk()?;
        let (blocks, &checksum) = rest.split_last_chunk::<4>()?;
        if cmf & 15 != 8 || cmf >> 4 > 7 || flags & 0x20 != 0 || !u16::from_be_bytes([cmf, flags]).is_multiple_of(31) {
            return None;
        }
        let window = 1 << ((cmf >> 4) + 8);
        let mut output = vec![0; size];
        let mut written = 0;
        let mut bits = Bits { bytes: blocks, position: 0 };
        let mut fixed = None;
        loop {
            let last = bits.read(1)? != 0;
            match bits.read(2)? {
                0 => {
                    bits.position = bits.position.next_multiple_of(8);
                    let len = bits.read(16)?;
                    if bits.read(16)? != (len ^ 0xffff) {
                        return None;
                    }
                    let start = bits.position / 8;
                    output.get_mut(written..written + len)?.copy_from_slice(blocks.get(start..start + len)?);
                    bits.position += len * 8;
                    written += len;
                }
                1 => {
                    if fixed.is_none() {
                        fixed = Self::fixed();
                    }
                    fixed.as_ref()?.decode_block(&mut bits, &mut output, &mut written, window)?;
                }
                // SAF stores the dynamic alphabet once in chunk 0x0b.
                2 => self.decode_block(&mut bits, &mut output, &mut written, window)?,
                _ => return None,
            }
            if last {
                break;
            }
        }
        (written == size && bits.position.div_ceil(8) == blocks.len() && adler32_slice(&output) == u32::from_be_bytes(checksum)).then_some(output)
    }
}
