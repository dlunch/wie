use alloc::vec::Vec;

use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};

use crate::{ThreadId, context::ArmCoreContext};

/// The guest threads and memory of an `ArmCore` at one moment.
pub struct ArmCoreState {
    pub running_thread: Option<ThreadId>,
    pub threads: Vec<CapturedThread>,
    /// For each thread its own stack, then its alternate stacks in allocation order.
    pub stacks: Vec<ThreadStack>,
    /// The contiguous ranges of mapped guest memory.
    pub memory_ranges: Vec<MemoryRange>,
    /// The contents of `memory_ranges`, one after another.
    pub memory: Vec<u8>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct CapturedThread {
    pub id: u32,
    pub context: ArmCoreContext,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ThreadStack {
    pub thread_id: u32,
    pub start: u32,
    pub end: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct MemoryRange {
    pub address: u32,
    pub size: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StateHeader {
    /// Zero if no thread was running. Thread ids start at one.
    running_thread: u32,
    thread_count: u32,
    stack_count: u32,
    memory_range_count: u32,
}

impl ArmCoreState {
    /// A `StateHeader`, the `CapturedThread`s, the `ThreadStack`s, the `MemoryRange`s and the memory.
    pub fn to_bytes(&self) -> Vec<u8> {
        let header = StateHeader {
            running_thread: self.running_thread.unwrap_or(0) as u32,
            thread_count: self.threads.len() as u32,
            stack_count: self.stacks.len() as u32,
            memory_range_count: self.memory_ranges.len() as u32,
        };
        [
            bytes_of(&header),
            cast_slice(&self.threads),
            cast_slice(&self.stacks),
            cast_slice(&self.memory_ranges),
            &self.memory,
        ]
        .concat()
    }
}
