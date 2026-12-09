use alloc::{format, vec::Vec};

use wie_util::{Result, WieError};

use super::{Address, Binary, Comparison, Op, Unary, Value};
use crate::sgs::Sgs;

#[derive(Clone, Copy)]
enum CellEncoding {
    Symbol,
    PoolIndex,
    PoolOffset,
}

struct Decoder<'a> {
    code: &'a [u8],
    gnex: bool,
    symbols: &'a [usize],
    sym_pool: usize,
    cells: usize,
}

impl Decoder<'_> {
    fn unit(&mut self) -> Result<u16> {
        if self.gnex {
            let (bytes, rest) = self
                .code
                .split_first_chunk::<2>()
                .ok_or_else(|| WieError::FatalError("Truncated GNEX word".into()))?;
            self.code = rest;
            Ok(u16::from_le_bytes(*bytes))
        } else {
            let (&byte, rest) = self
                .code
                .split_first()
                .ok_or_else(|| WieError::FatalError("Truncated GVM instruction".into()))?;
            self.code = rest;
            Ok(u16::from(byte))
        }
    }

    fn constant(&mut self) -> Result<i32> {
        let value = self.unit()?;
        Ok(if self.gnex { i32::from(value as i16) } else { i32::from(value as i8) })
    }

    fn wide(&mut self) -> Result<u32> {
        let high = u32::from(self.unit()?);
        let low = u32::from(self.unit()?);
        Ok(if self.gnex { high << 16 | low } else { high << 8 | low })
    }

    fn cell(&mut self, encoding: CellEncoding) -> Result<i32> {
        let cell = match encoding {
            CellEncoding::Symbol => {
                let symbol = usize::from(self.unit()?);
                *self
                    .symbols
                    .get(symbol)
                    .ok_or_else(|| WieError::FatalError(format!("Invalid SGS symbol {symbol}")))?
            }
            CellEncoding::PoolIndex => usize::from(self.unit()?) + 1,
            CellEncoding::PoolOffset => {
                let offset = self.wide()? as usize;
                let bytes = offset
                    .checked_sub(self.sym_pool)
                    .filter(|&bytes| bytes.is_multiple_of(4))
                    .ok_or_else(|| WieError::FatalError(format!("Invalid SGS pool offset {offset:#x}")))?;
                1 + bytes / 4
            }
        };
        if cell >= self.cells {
            return Err(WieError::FatalError(format!("SGS cell {cell} outside symbol pool")));
        }
        Ok(cell as i32)
    }

    fn address(&mut self, mode: usize, encoding: CellEncoding) -> Result<Address> {
        let base = self.cell(encoding)?;
        Ok(match mode {
            // A[B[k]] and A[B] both resolve to A plus a single index cell.
            0 => {
                let index = self.cell(encoding)? + self.constant()?;
                Address::Indexed { base, index }
            }
            1 => Address::Indexed {
                base,
                index: self.cell(encoding)?,
            },
            2 => Address::Cell(base + self.constant()?),
            _ => Address::Cell(base),
        })
    }

    fn op(&mut self) -> Result<Op> {
        let wire = self.unit()?;
        if wire == 0xff {
            return Ok(Op::End);
        }

        // The core opcode sequences have the same order. GNEX inserted media operands and
        // reserved a block before multiplication; GVM embeds its library number in the opcode.
        let op = if self.gnex {
            wire
        } else {
            match wire {
                0x00..=0x05 => wire,
                0x06..=0x13 => wire + 1,
                0x14..=0x27 => wire + 0x3c,
                0x28..=0x2c => wire + 0x3d,
                0x2d..=0x31 => wire + 0x3e,
                0x32..=0x36 => wire + 0x3f,
                0x37..=0x43 => wire + 0x40,
                0x44..=0x50 => wire + 0x41,
                _ => return Ok(Op::Library(wire - 0x51)),
            }
        };
        const CMP: [Comparison; 6] = [
            Comparison::Greater,
            Comparison::Less,
            Comparison::GreaterEqual,
            Comparison::LessEqual,
            Comparison::Equal,
            Comparison::NotEqual,
        ];

        let enc = CellEncoding::Symbol;
        Ok(match op {
            0x00 => Op::Nop,
            0x01..=0x04 => Op::Push(Value::Cell(self.address(usize::from(op - 1), enc)?)),
            0x05 => Op::Push(Value::Immediate(self.constant()?)),
            0x06 => Op::Push(Value::Immediate(i32::from(self.unit()?))),
            0x07 => {
                let wide = self.wide()?;
                Op::Push(Value::Immediate(if self.gnex { wide as i32 } else { i32::from(wide as i16) }))
            }
            0x08..=0x0b => Op::Store(self.address(usize::from(op - 0x08), enc)?, false),
            0x0c => Op::SaveDepth,
            0x0d => Op::RestoreDepth,
            0x0e => Op::Unary(Unary::Increment),
            0x0f => Op::Unary(Unary::Decrement),
            0x10 => Op::Duplicate,
            0x11 => Op::Unary(Unary::Negate),
            0x12 => Op::Swap,
            0x13 => Op::Binary(Binary::Add),
            0x14 => Op::Binary(Binary::Subtract),
            0x50 => Op::Binary(Binary::Multiply),
            0x51 => Op::Binary(Binary::Divide),
            0x52 => Op::Binary(Binary::Remainder),
            0x53 => Op::Binary(Binary::And),
            0x54 => Op::Binary(Binary::Or),
            0x55 => Op::Unary(Unary::Not),
            0x56 => Op::Binary(Binary::Xor),
            0x57 => Op::Binary(Binary::ShiftRight),
            0x58 => Op::Binary(Binary::ShiftLeft),
            0x59..=0x5e => Op::Binary(Binary::Compare(CMP[usize::from(op - 0x59)])),
            0x5f..=0x76 => {
                let mode = usize::from(op - 0x5f);
                let dst = self.address(mode / 6, enc)?;
                let src = match mode % 6 {
                    4 => Value::Immediate(self.constant()?),
                    5 => Value::Immediate(i32::from(self.unit()?)),
                    mode => Value::Cell(self.address(mode, enc)?),
                };
                Op::Assign(dst, src)
            }
            0x77..=0x7a => Op::Increment(self.address(usize::from(op - 0x77), enc)?, self.constant()?),
            0x7b..=0x80 => Op::Branch(CMP[usize::from(op - 0x7b)], self.constant()?, self.wide()? as usize),
            0x81 => Op::Jump(self.wide()? as usize),
            0x82 => Op::Branch(Comparison::NotEqual, 0, self.wide()? as usize),
            0x83 => Op::Branch(Comparison::Equal, 0, self.wide()? as usize),
            0x85 => Op::Call(self.wide()? as usize),
            0x86 => Op::Return,
            0x89..=0x8c => Op::Store(self.address(usize::from(op - 0x89), enc)?, true),
            0x8d => Op::Reference(self.cell(enc)? + self.constant()?),
            0x8e => Op::Reference(self.cell(enc)?),
            0x8f => Op::LoadIndirect,
            0x90 => Op::StoreIndirect(false),
            0x91 => Op::StoreIndirect(true),
            0x92 => Op::Library(self.unit()?),
            0x94..=0x99 => Op::DirectDraw(op - 0x94),
            0xca..=0xe7 => {
                let enc = if op < 0xd9 { CellEncoding::PoolOffset } else { CellEncoding::PoolIndex };
                let form = (op - 0xca) % 15;
                if form == 14 {
                    return Ok(Op::Reference(self.cell(enc)?));
                }
                let indexed = matches!(form, 0 | 2 | 4..=6 | 10 | 12);
                let dst = self.address(if indexed { 1 } else { 3 }, enc)?;
                match form {
                    0 | 1 => Op::Push(Value::Cell(dst)),
                    2 | 3 => Op::Store(dst, false),
                    4 | 7 => Op::Assign(dst, Value::Cell(self.address(1, enc)?)),
                    5 | 8 => Op::Assign(dst, Value::Cell(self.address(3, enc)?)),
                    6 | 9 => Op::Assign(dst, Value::Immediate(self.constant()?)),
                    10 | 11 => Op::Increment(dst, self.constant()?),
                    _ => Op::Store(dst, true),
                }
            }
            0xe8..=0xf3 => {
                let form = op - 0xe8;
                let enc = match form % 3 {
                    0 => CellEncoding::Symbol,
                    1 => CellEncoding::PoolOffset,
                    _ => CellEncoding::PoolIndex,
                };
                let a = self.cell(enc)?;
                match form / 3 {
                    0 => Op::AddCells(a, self.cell(enc)?, self.constant()?),
                    1 => Op::AddCells(a, self.cell(enc)?, 0),
                    2 => Op::AddCell(a),
                    _ => Op::Reference(a.wrapping_add(self.constant()?)),
                }
            }
            _ => return Err(WieError::Unimplemented(format!("SGS opcode {wire:#x}"))),
        })
    }
}

type Program = (Vec<(usize, Op)>, [Option<usize>; 11]);

pub fn program(sgs: &Sgs) -> Result<Program> {
    let mut decoder = Decoder {
        code: sgs.code,
        gnex: sgs.gnex,
        symbols: &sgs.symbols,
        sym_pool: sgs.sym_pool,
        cells: sgs.cells.len(),
    };
    let mut instructions = Vec::new();
    while !decoder.code.is_empty() {
        let offset = sgs.code_base + sgs.code.len() - decoder.code.len();
        let op = decoder
            .op()
            .map_err(|error| WieError::FatalError(format!("SGS at {offset:#x}: {error}")))?;
        instructions.push((offset, op));
    }
    let offsets: Vec<_> = instructions.iter().map(|&(pc, _)| pc).collect();
    let index = |offset| {
        offsets
            .binary_search(&offset)
            .map_err(|_| WieError::FatalError(format!("Invalid SGS instruction target {offset:#x}")))
    };
    let mut entries = [None; 11];
    for (entry, offset) in entries.iter_mut().zip(sgs.entries) {
        if offset != 0 {
            *entry = Some(index(offset)?);
        }
    }
    for (_, op) in &mut instructions {
        if let Op::Jump(target) | Op::Branch(_, _, target) | Op::Call(target) = op {
            *target = index(*target)?;
        }
    }
    Ok((instructions, entries))
}
