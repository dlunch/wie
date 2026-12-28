#![no_std]
extern crate alloc;

pub mod api;
mod context;
mod globals;
mod method;
#[cfg(test)]
mod test_context;

pub use self::context::{WIPICAllocation, WIPICContext, WIPICResult};
pub use self::method::{MethodBody, MethodImpl, WIPICMethodError, WIPICMethodResult};

use alloc::boxed::Box;

pub type WIPICMethodBody = Box<dyn MethodBody>;
