use alloc::{collections::BTreeMap, format, string::String, vec::Vec};
use core::ops::Range;

use crate::{ThreadId, context::ArmCoreContext};

/// The guest threads and memory of an `ArmCore` at one moment.
pub struct ArmCoreState {
    pub running_thread: Option<ThreadId>,
    pub threads: Vec<CapturedThread>,
    pub memory: Vec<CapturedMemory>,
}

pub struct CapturedThread {
    pub id: ThreadId,
    pub context: ArmCoreContext,
    /// The thread's own stack, then its alternate stacks in allocation order.
    pub stacks: Vec<Range<u32>>,
}

/// A contiguous range of mapped guest memory.
pub struct CapturedMemory {
    pub address: u32,
    pub bytes: Vec<u8>,
}

impl ArmCoreState {
    /// `threads.txt` describes the threads. Each memory range is a raw file named after its address.
    pub fn into_files(self) -> BTreeMap<String, Vec<u8>> {
        let mut threads = String::new();
        for thread in &self.threads {
            let marker = if Some(thread.id) == self.running_thread { " (running)" } else { "" };
            threads += &format!("Thread {}{marker}\n{}", thread.id, thread.context);
            for stack in &thread.stacks {
                threads += &format!("Stack: {:#x}..{:#x}\n", stack.start, stack.end);
            }
            threads.push('\n');
        }

        let mut files = BTreeMap::from([("threads.txt".into(), threads.into_bytes())]);
        for memory in self.memory {
            files.insert(format!("{:08x}.bin", memory.address), memory.bytes);
        }
        files
    }
}
