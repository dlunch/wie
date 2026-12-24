use core::fmt::{Display, Formatter, Result};

use bytemuck::{Pod, Zeroable};

use crate::engine::{ArmEngine, ArmRegister};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ArmCoreContext {
    pub r0: u32,
    pub r1: u32,
    pub r2: u32,
    pub r3: u32,
    pub r4: u32,
    pub r5: u32,
    pub r6: u32,
    pub r7: u32,
    pub r8: u32,
    pub sb: u32,
    pub sl: u32,
    pub fp: u32,
    pub ip: u32,
    pub sp: u32,
    pub lr: u32,
    pub pc: u32,
    pub cpsr: u32,
}

impl ArmCoreContext {
    pub fn save(engine: &dyn ArmEngine) -> Self {
        Self {
            r0: engine.reg_read(ArmRegister::R0),
            r1: engine.reg_read(ArmRegister::R1),
            r2: engine.reg_read(ArmRegister::R2),
            r3: engine.reg_read(ArmRegister::R3),
            r4: engine.reg_read(ArmRegister::R4),
            r5: engine.reg_read(ArmRegister::R5),
            r6: engine.reg_read(ArmRegister::R6),
            r7: engine.reg_read(ArmRegister::R7),
            r8: engine.reg_read(ArmRegister::R8),
            sb: engine.reg_read(ArmRegister::SB),
            sl: engine.reg_read(ArmRegister::SL),
            fp: engine.reg_read(ArmRegister::FP),
            ip: engine.reg_read(ArmRegister::IP),
            sp: engine.reg_read(ArmRegister::SP),
            lr: engine.reg_read(ArmRegister::LR),
            pc: engine.reg_read(ArmRegister::PC),
            cpsr: engine.reg_read(ArmRegister::Cpsr),
        }
    }

    pub fn restore(&self, engine: &mut dyn ArmEngine) {
        engine.reg_write(ArmRegister::R0, self.r0);
        engine.reg_write(ArmRegister::R1, self.r1);
        engine.reg_write(ArmRegister::R2, self.r2);
        engine.reg_write(ArmRegister::R3, self.r3);
        engine.reg_write(ArmRegister::R4, self.r4);
        engine.reg_write(ArmRegister::R5, self.r5);
        engine.reg_write(ArmRegister::R6, self.r6);
        engine.reg_write(ArmRegister::R7, self.r7);
        engine.reg_write(ArmRegister::R8, self.r8);
        engine.reg_write(ArmRegister::SB, self.sb);
        engine.reg_write(ArmRegister::SL, self.sl);
        engine.reg_write(ArmRegister::FP, self.fp);
        engine.reg_write(ArmRegister::IP, self.ip);
        engine.reg_write(ArmRegister::SP, self.sp);
        engine.reg_write(ArmRegister::LR, self.lr);
        engine.reg_write(ArmRegister::PC, self.pc);
        engine.reg_write(ArmRegister::Cpsr, self.cpsr);
    }
}

impl Display for ArmCoreContext {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        writeln!(
            f,
            "R0: {:#x} R1: {:#x} R2: {:#x} R3: {:#x} R4: {:#x} R5: {:#x} R6: {:#x} R7: {:#x} R8: {:#x}",
            self.r0, self.r1, self.r2, self.r3, self.r4, self.r5, self.r6, self.r7, self.r8,
        )?;
        writeln!(
            f,
            "SB: {:#x} SL: {:#x} FP: {:#x} IP: {:#x} SP: {:#x} LR: {:#x} PC: {:#x}",
            self.sb, self.sl, self.fp, self.ip, self.sp, self.lr, self.pc,
        )?;
        writeln!(f, "CPSR: {:032b}", self.cpsr)
    }
}
