use glam::DAffine3;

use crate::fixed::{Affine, AffineRow, Fixed};

/// Reads little-endian fields of up to 24 bits from a byte stream, least significant bit first. Byte-aligned
/// 8- and 16-bit reads are plain little-endian integers. Reads past the end yield zero bits.
pub struct Bits<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Bits<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    pub fn unsigned(&mut self, bits: u32) -> u32 {
        let start = self.position / 8;
        let window = (0..4).fold(0u32, |window, index| {
            window | u32::from(self.data.get(start + index).copied().unwrap_or(0)) << (8 * index)
        });
        let value = (window >> (self.position % 8)) & ((1 << bits) - 1);
        self.position += bits as usize;
        value
    }

    pub fn signed(&mut self, bits: u32) -> i32 {
        let shift = 32 - bits;
        ((self.unsigned(bits) << shift) as i32) >> shift
    }

    pub fn skip(&mut self, bits: usize) {
        self.position += bits;
    }

    /// A 3x4 matrix as 12 signed 16-bit row-major elements, rotation 4096 = 1.0 and translation in model units.
    pub fn matrix(&mut self) -> DAffine3 {
        let rows = [(); 3].map(|_| AffineRow {
            rotation: [(); 3].map(|_| Fixed(self.signed(16))),
            translation: self.signed(16),
        });
        Affine { rows }.into()
    }

    /// Moves to the next byte boundary.
    pub fn align(&mut self) {
        self.position = self.position.next_multiple_of(8);
    }
}
