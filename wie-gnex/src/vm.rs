use alloc::{format, vec::Vec};

use wie_util::{Result, WieError};

use crate::sgs::Sgs;

pub use self::media::{HEAP_BYTES, Media, MediaPool};

mod decode;
mod media;

#[derive(Clone, Copy)]
enum Address {
    Cell(i32),
    Indexed { base: i32, index: i32 },
}

#[derive(Clone, Copy)]
enum Value {
    Cell(Address),
    Immediate(i32),
}

#[derive(Clone, Copy)]
enum Comparison {
    Greater,
    Less,
    GreaterEqual,
    LessEqual,
    Equal,
    NotEqual,
}

impl Comparison {
    fn test(self, lhs: i32, rhs: i32) -> bool {
        match self {
            Self::Greater => lhs > rhs,
            Self::Less => lhs < rhs,
            Self::GreaterEqual => lhs >= rhs,
            Self::LessEqual => lhs <= rhs,
            Self::Equal => lhs == rhs,
            Self::NotEqual => lhs != rhs,
        }
    }
}

#[derive(Clone, Copy)]
enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    And,
    Or,
    Xor,
    ShiftRight,
    ShiftLeft,
    Compare(Comparison),
}

#[derive(Clone, Copy)]
enum Unary {
    Increment,
    Decrement,
    Negate,
    Not,
}

#[derive(Clone, Copy)]
enum Op {
    Nop,
    Push(Value),
    Store(Address, bool),
    Assign(Address, Value),
    Increment(Address, i32),
    Reference(i32),
    LoadIndirect,
    StoreIndirect(bool),
    Duplicate,
    Swap,
    SaveDepth,
    RestoreDepth,
    Unary(Unary),
    Binary(Binary),
    AddCells(i32, i32, i32),
    AddCell(i32),
    Jump(usize),
    Branch(Comparison, i32, usize),
    Call(usize),
    Return,
    Library(u16),
    DirectDraw(u16),
    End,
}

pub enum Step {
    Continue,
    End,
    Library(u32, usize),
}

pub struct Vm {
    pub gnex: bool,
    pub cells: Vec<i32>,
    pub symbols: Vec<usize>,
    pub media: MediaPool,
    pub stack: Vec<i32>,
    instructions: Vec<(usize, Op)>,
    entries: [Option<usize>; 11],
    pc: usize,
    returns: Vec<usize>,
    saved_depth: usize,
}

impl Vm {
    pub fn new(sgs: Sgs) -> Result<Self> {
        let (instructions, entries) = decode::program(&sgs)?;
        Ok(Self {
            gnex: sgs.gnex,
            cells: sgs.cells,
            symbols: sgs.symbols,
            media: sgs.media,
            stack: Vec::new(),
            instructions,
            entries,
            pc: 0,
            returns: Vec::new(),
            saved_depth: 0,
        })
    }

    pub fn start(&mut self, entry_index: usize) -> Result<bool> {
        let Some(pc) = self.entries.get(entry_index).copied().flatten() else {
            return Ok(false);
        };
        self.pc = pc;
        self.stack.clear();
        self.returns.clear();
        self.saved_depth = 0;
        Ok(true)
    }

    fn address(&self, address: Address) -> Result<usize> {
        let index = match address {
            Address::Cell(cell) => cell,
            Address::Indexed { base, index } => {
                let offset = self.cells.get(index as usize).ok_or(WieError::InvalidMemoryAccess(index as u32))?;
                base.wrapping_add(*offset)
            }
        };
        if index <= 0 || index as usize >= self.cells.len() {
            return Err(WieError::InvalidMemoryAccess(index as u32));
        }
        Ok(index as usize)
    }

    fn value(&self, source: Value) -> Result<i32> {
        match source {
            Value::Immediate(value) => Ok(value),
            Value::Cell(address) => Ok(self.cells[self.address(address)?]),
        }
    }

    fn width(&self, value: i32) -> i32 {
        if self.gnex { value } else { i32::from(value as i16) }
    }

    fn pop(&mut self) -> Result<i32> {
        self.stack.pop().ok_or_else(|| WieError::FatalError("SGS operand stack underflow".into()))
    }

    pub fn step(&mut self) -> Result<Step> {
        let &(offset, op) = self
            .instructions
            .get(self.pc)
            .ok_or_else(|| WieError::FatalError("SGS program counter outside code".into()))?;
        self.pc += 1;
        self.execute(op, offset)
            .map_err(|error| WieError::FatalError(format!("SGS at {offset:#x}: {error}")))
    }

    fn execute(&mut self, op: Op, offset: usize) -> Result<Step> {
        match op {
            Op::Nop => {}
            Op::Push(source) => {
                let value = self.value(source)?;
                self.stack.push(self.width(value));
            }
            Op::Store(dst, keep) => {
                let address = self.address(dst)?;
                let value = self.pop()?;
                self.cells[address] = value;
                if keep {
                    self.stack.push(value);
                }
            }
            Op::Assign(dst, src) => {
                let addr = self.address(dst)?;
                self.cells[addr] = self.width(self.value(src)?);
            }
            Op::Increment(dst, delta) => {
                let addr = self.address(dst)?;
                self.cells[addr] = self.width(self.cells[addr].wrapping_add(delta));
            }
            Op::Reference(cell) => self.stack.push(self.width(cell)),
            Op::LoadIndirect | Op::StoreIndirect(_) => {
                let store = matches!(op, Op::StoreIndirect(_));
                let value = if store { self.pop()? } else { 0 };
                let reference = self.pop()?;
                let reference = if self.gnex { reference } else { i32::from(reference as u16) };
                let addr = self.address(Address::Cell(reference))?;
                if store {
                    self.cells[addr] = value;
                    if matches!(op, Op::StoreIndirect(true)) {
                        self.stack.push(value);
                    }
                } else {
                    self.stack.push(self.cells[addr]);
                }
            }
            Op::Duplicate => {
                let value = *self.stack.last().ok_or_else(|| WieError::FatalError("SGS dup on empty stack".into()))?;
                self.stack.push(value);
            }
            Op::Swap => {
                let rhs = self.pop()?;
                let lhs = self.pop()?;
                self.stack.extend([rhs, lhs]);
            }
            Op::SaveDepth => self.saved_depth = self.stack.len(),
            Op::RestoreDepth => self.stack.truncate(self.saved_depth),
            Op::Unary(unary) => {
                let value = self.pop()?;
                let result = match unary {
                    Unary::Increment => value.wrapping_add(1),
                    Unary::Decrement => value.wrapping_sub(1),
                    Unary::Negate => value.wrapping_neg(),
                    Unary::Not => i32::from(value == 0),
                };
                self.stack.push(self.width(result));
            }
            Op::Binary(binary) => {
                let rhs = self.pop()?;
                let lhs = self.pop()?;
                let value = match binary {
                    Binary::Add => lhs.wrapping_add(rhs),
                    Binary::Subtract => lhs.wrapping_sub(rhs),
                    Binary::Multiply => lhs.wrapping_mul(rhs),
                    Binary::Divide | Binary::Remainder if rhs == 0 => return Err(WieError::FatalError("SGS division by zero".into())),
                    Binary::Divide => lhs.wrapping_div(rhs),
                    Binary::Remainder => lhs.wrapping_rem(rhs),
                    Binary::And => lhs & rhs,
                    Binary::Or => lhs | rhs,
                    Binary::Xor => lhs ^ rhs,
                    Binary::ShiftRight => lhs.wrapping_shr(rhs as u32),
                    Binary::ShiftLeft => lhs.wrapping_shl(rhs as u32),
                    Binary::Compare(op) => i32::from(op.test(lhs, rhs)),
                };
                self.stack.push(self.width(value));
            }
            Op::AddCells(a, b, delta) => {
                let lhs = self.value(Value::Cell(Address::Cell(a)))?;
                let rhs = self.value(Value::Cell(Address::Cell(b)))?;
                self.stack.push(lhs.wrapping_add(rhs).wrapping_add(delta));
            }
            Op::AddCell(cell) => {
                let lhs = self.pop()?;
                let rhs = self.value(Value::Cell(Address::Cell(cell)))?;
                self.stack.push(lhs.wrapping_add(rhs));
            }
            Op::Jump(target) => self.pc = target,
            Op::Branch(cmp, rhs, target) => {
                if cmp.test(self.pop()?, rhs) {
                    self.pc = target;
                }
            }
            Op::Call(target) => {
                self.returns.push(self.pc);
                self.pc = target;
            }
            Op::Return => {
                // The compiler emits ret for an early return even in an event entry.
                let Some(next) = self.returns.pop() else {
                    return Ok(Step::End);
                };
                self.pc = next;
            }
            Op::Library(n) => return Ok(Step::Library(u32::from(n), offset)),
            Op::DirectDraw(n) => return Ok(Step::Library(0x10000 + u32::from(n), offset)),
            Op::End => return Ok(Step::End),
        }
        Ok(Step::Continue)
    }
}
