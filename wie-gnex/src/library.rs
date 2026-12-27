mod abi;
mod files;
mod graphics;
mod math;
mod memory;
mod network;
mod sound;
mod swerve;
mod system;

use alloc::format;

use wie_backend::{Options, System};
use wie_util::{Result, WieError};

use self::{files::Files, graphics::Graphics, memory::Heap, sound::Sound, swerve::scene::Scene, system::Device};
use crate::{emulator::Events, vm::Vm};

// The SDK's generic failure and unsupported-feature results (`S_*_R_FAIL`, `S_*_R_NOTSUPPORT` in SScript.h).
const R_FAIL: i32 = -1;
const R_NOTSUPPORT: i32 = -2;

pub struct Library {
    pub graphics: Graphics,
    device: Device,
    files: Files,
    sound: Sound,
    heap: Heap,
    scene: Scene,
}

impl Library {
    pub fn new(width: u32, height: u32, options: Options, lcd_class: i32) -> Self {
        Self {
            graphics: Graphics::new(width, height),
            device: Device::new(options, lcd_class),
            files: Files::default(),
            sound: Sound::default(),
            heap: Heap::default(),
            scene: Scene::default(),
        }
    }

    /// Runs library call `number` and reports whether the script ends after it.
    pub async fn call(&mut self, number: u32, vm: &mut Vm, system: &System, events: &Events) -> Result<bool> {
        let mut context = Context {
            library: self,
            vm,
            system,
            events,
        };
        abi::call(&mut context, number).await
    }
}

/// What a library call can reach: the library state, the script VM and the host.
pub struct Context<'a> {
    library: &'a mut Library,
    vm: &'a mut Vm,
    system: &'a System,
    events: &'a Events,
}

impl Context<'_> {
    async fn procedure<Args, F: Api<Args, ()>>(&mut self, name: &str, api: F) -> Result<bool> {
        api.invoke(self, name).await?;
        Ok(false)
    }

    async fn function<Args, R: ReturnValue, F: Api<Args, R>>(&mut self, name: &str, api: F) -> Result<bool> {
        let value = api.invoke(self, name).await?.into_cell();
        self.push(value);
        Ok(false)
    }

    /// Runs an API whose result this platform's callers do not consume.
    async fn discarding<Args, F: Api<Args, i32>>(&mut self, name: &str, api: F) -> Result<bool> {
        api.invoke(self, name).await?;
        Ok(false)
    }

    /// Runs an API after which the script stops until the next event.
    async fn end_script<Args, F: Api<Args, ()>>(&mut self, name: &str, api: F) -> Result<bool> {
        api.invoke(self, name).await?;
        Ok(true)
    }

    fn stub_procedure(&mut self, name: &str, count: usize) -> Result<bool> {
        self.pop_stub(name, count)?;
        Ok(false)
    }

    fn stub_function(&mut self, name: &str, count: usize, value: i32) -> Result<bool> {
        self.pop_stub(name, count)?;
        self.push(value);
        Ok(false)
    }

    fn arguments_start(&self, name: &str, count: usize) -> Result<usize> {
        self.vm
            .stack
            .len()
            .checked_sub(count)
            .ok_or_else(|| WieError::FatalError(format!("{name} requires {count} stack arguments")))
    }

    fn pop<const N: usize>(&mut self, name: &str) -> Result<[i32; N]> {
        let start = self.arguments_start(name, N)?;
        let mut arguments = [0; N];
        arguments.copy_from_slice(&self.vm.stack[start..]);
        self.vm.stack.truncate(start);
        Ok(arguments)
    }

    fn pop_stub(&mut self, name: &str, count: usize) -> Result<()> {
        let start = self.arguments_start(name, count)?;
        tracing::warn!("stub {name}({:?})", &self.vm.stack[start..]);
        self.vm.stack.truncate(start);
        Ok(())
    }

    fn push(&mut self, value: i32) {
        // GVM stack cells are 16 bits wide.
        let value = if self.vm.gnex { value } else { value as i16 as i32 };
        self.vm.stack.push(value);
    }
}

/// A script stack cell converted to an API parameter.
trait Argument {
    fn from_cell(cell: i32) -> Self;
}

impl Argument for i32 {
    fn from_cell(cell: i32) -> Self {
        cell
    }
}

// GNEX float APIs pass IEEE 754 single-precision bits in an integer cell.
impl Argument for f32 {
    fn from_cell(cell: i32) -> Self {
        f32::from_bits(cell as u32)
    }
}

/// An API result converted to a script stack cell.
trait ReturnValue {
    fn into_cell(self) -> i32;
}

impl ReturnValue for i32 {
    fn into_cell(self) -> i32 {
        self
    }
}

impl ReturnValue for f32 {
    fn into_cell(self) -> i32 {
        self.to_bits() as i32
    }
}

/// An API function whose parameters, taken from the script stack, determine how many cells a call pops.
trait Api<Args, R> {
    async fn invoke(self, context: &mut Context<'_>, name: &str) -> Result<R>;
}

macro_rules! impl_api {
    ($count:literal $(, $cell:ident: $arg:ident)*) => {
        impl<F, R, $($arg: Argument),*> Api<($($arg,)*), R> for F
        where
            F: for<'a> AsyncFnOnce(&mut Context<'a>, $($arg),*) -> Result<R>,
        {
            async fn invoke(self, context: &mut Context<'_>, name: &str) -> Result<R> {
                let [$($cell),*] = context.pop::<$count>(name)?;
                self(context, $($arg::from_cell($cell)),*).await
            }
        }
    };
}

impl_api!(0);
impl_api!(1, c0: A0);
impl_api!(2, c0: A0, c1: A1);
impl_api!(3, c0: A0, c1: A1, c2: A2);
impl_api!(4, c0: A0, c1: A1, c2: A2, c3: A3);
impl_api!(5, c0: A0, c1: A1, c2: A2, c3: A3, c4: A4);
impl_api!(6, c0: A0, c1: A1, c2: A2, c3: A3, c4: A4, c5: A5);
impl_api!(7, c0: A0, c1: A1, c2: A2, c3: A3, c4: A4, c5: A5, c6: A6);
impl_api!(8, c0: A0, c1: A1, c2: A2, c3: A3, c4: A4, c5: A5, c6: A6, c7: A7);
impl_api!(9, c0: A0, c1: A1, c2: A2, c3: A3, c4: A4, c5: A5, c6: A6, c7: A7, c8: A8);
