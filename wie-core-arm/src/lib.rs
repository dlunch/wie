#![no_std]
extern crate alloc;

mod allocator;
mod aot;
mod context;
mod core;
mod engine;
mod function;
mod gdb;
mod state;
pub mod stdlib;
mod thread;
mod thread_wrapper;

pub type ThreadId = usize;

pub use self::{
    allocator::Allocator,
    context::ArmCoreContext,
    core::{AlternateStack, ArmCore, HEAP_BASE, HEAP_SIZE, RUN_FUNCTION_LR, RunFunctionResult},
    function::{DoNothing, EmulatedFunction, EmulatedFunctionParam, JumpTo, RegisteredFunction, RegisteredFunctionHolder, ResultWriter, SvcId},
};
