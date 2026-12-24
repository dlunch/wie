use alloc::vec::Vec;
use core::{iter::once, ops::Range};

use bytemuck::Zeroable;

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
            sp: stack_base + STACK_SIZE,
            cpsr: 0x10, // USR32
            ..ArmCoreContext::zeroed()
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
