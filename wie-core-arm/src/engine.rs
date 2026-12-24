mod arm32_cpu;
mod debugged_arm32_cpu;

use alloc::vec::Vec;
use core::ops::Range;

use wie_core_arm_aot::{CompiledArtifact, PreparationFuture};
use wie_util::{AsAny, Result};

pub use arm32_cpu::Arm32CpuEngine;
pub(crate) use arm32_cpu::EmulatedMemory;
pub use debugged_arm32_cpu::DebuggedArm32CpuEngine;
pub(crate) use debugged_arm32_cpu::{DebugBreakpointKind, DebugInner, DebugSignal, DebugStopReason};

pub enum EngineStopReason {
    End,
    Yield,
    Svc { category: u32, lr: u32, spsr: u32 },
}

pub struct EngineRunResult {
    pub stop_reason: EngineStopReason,
    /// Interpreted instructions; compiled execution does not consume this budget.
    pub budget_consumed: u32,
}

pub trait ArmEngine: Send + AsAny {
    fn run(&mut self, end: u32, count: u32) -> Result<EngineRunResult>;
    fn reg_write(&mut self, reg: ArmRegister, value: u32);
    fn reg_read(&self, reg: ArmRegister) -> u32;
    fn mem_map(&mut self, address: u32, size: usize);
    fn mem_write(&mut self, address: u32, data: &[u8]) -> Result<()>;
    fn mem_read(&mut self, address: u32, result: &mut [u8]) -> Result<usize>;
    /// Adjacent mapped pages form one range.
    fn mapped_ranges(&self) -> Vec<Range<u64>>;
    fn record_image(&mut self, address: u32, size: usize);
    fn begin_preparation(&mut self) -> Result<Option<PreparationFuture>>;
    fn is_preparing(&self) -> bool;
    fn finish_preparation(&mut self, result: Result<CompiledArtifact>);
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ArmRegister {
    R0,
    R1,
    R2,
    R3,
    R4,
    R5,
    R6,
    R7,
    R8,
    SB,
    SL,
    FP,
    IP,
    SP,
    LR,
    PC,
    Cpsr,
}
