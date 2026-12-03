use alloc::vec::Vec;
use core::{iter::once, ops::Range};

use wie_util::Result;

use crate::{Allocator, ArmCore, context::ArmCoreContext};

const STACK_SIZE: u32 = 0x10000; // 64 KB

pub struct ThreadState {
    core: ArmCore,
    pub context: ArmCoreContext,
    stack: Range<u32>,
    pub alternate_stacks: Vec<Range<u32>>,
}

impl ThreadState {
    pub fn new(mut core: ArmCore) -> Result<Self> {
        let stack_base = Allocator::alloc(&mut core, STACK_SIZE)?;
        let context = ArmCoreContext {
            r0: 0,
            r1: 0,
            r2: 0,
            r3: 0,
            r4: 0,
            r5: 0,
            r6: 0,
            r7: 0,
            r8: 0,
            sb: 0,
            sl: 0,
            fp: 0,
            ip: 0,
            sp: stack_base + STACK_SIZE,
            lr: 0,
            pc: 0,
            cpsr: 0x10, // USR32
        };

        Ok(Self {
            core,
            context,
            stack: stack_base..stack_base + STACK_SIZE,
            alternate_stacks: Vec::new(),
        })
    }

    pub fn stacks(&self) -> impl Clone + Iterator<Item = &Range<u32>> {
        once(&self.stack).chain(self.alternate_stacks.iter())
    }
}

impl Drop for ThreadState {
    fn drop(&mut self) {
        if let Err(err) = Allocator::free(&mut self.core, self.stack.start, STACK_SIZE) {
            tracing::error!("Failed to free thread stack: {err}");
        }
    }
}
