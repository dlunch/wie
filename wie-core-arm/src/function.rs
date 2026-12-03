use alloc::boxed::Box;
use core::{future::Future, marker::PhantomData};

use wie_util::Result;

use crate::{ArmCore, engine::ArmRegister};

#[async_trait::async_trait]
pub trait RegisteredFunction: Sync + Send {
    async fn call(&self, core: &mut ArmCore) -> Result<()>;
}

#[derive(Copy, Clone)]
pub struct SvcId(pub u32);

pub struct RegisteredFunctionHolder<F, C, R, P>
where
    F: EmulatedFunction<C, R, P> + 'static,
    C: Clone + 'static,
    R: ResultWriter<R>,
{
    function: Box<F>,
    context: C,
    _phantom: PhantomData<(C, R, P)>,
}

impl<F, C, R, P> RegisteredFunctionHolder<F, C, R, P>
where
    F: EmulatedFunction<C, R, P> + 'static,
    C: Clone + 'static,
    R: ResultWriter<R>,
{
    pub fn new(function: F, context: &C) -> Self {
        Self {
            function: Box::new(function),
            context: context.clone(),
            _phantom: PhantomData,
        }
    }
}

#[async_trait::async_trait]
impl<F, C, R, P> RegisteredFunction for RegisteredFunctionHolder<F, C, R, P>
where
    F: EmulatedFunction<C, R, P> + 'static + Sync + Send,
    C: Clone + Sync + Send + 'static,
    R: ResultWriter<R> + Sync + Send,
    P: Sync + Send,
{
    async fn call(&self, core: &mut ArmCore) -> Result<()> {
        let (pc, lr) = core.read_pc_lr()?;

        tracing::trace!("Registered function called at {pc:#x}, LR: {lr:#x}");

        let mut new_context = self.context.clone();

        let result = self.function.call(core, &mut new_context).await?;
        result.write(core, lr)?;

        Ok(())
    }
}

trait FnHelper<'a, C, R, P> {
    type Output: Future<Output = Result<R>> + 'a + Send;
    fn do_call(&self, core: &'a mut ArmCore, context: &'a mut C) -> Self::Output;
}

macro_rules! generate_fn_helper {
    ($($arg: ident),*) => {
        impl<'a, F, Fut, C, R, $($arg),*> FnHelper<'a, C, R, ($($arg,)*)> for F
        where
            F: Fn(&'a mut ArmCore, &'a mut C, $($arg),*) -> Fut,
            Fut: Future<Output = Result<R>> + 'a + Send,
            C: 'a,
            R: 'a,
            $($arg: EmulatedFunctionParam<$arg>),*
        {
            type Output = Fut;
            #[allow(unused_variables, unused_assignments, non_snake_case, unused_mut)]
            fn do_call(&self, core: &'a mut ArmCore, context: &'a mut C) -> Fut {
                let mut index = 0;
                $(
                    let $arg = $arg::get(core, index);
                    index += 1;
                )*
                self(core, context, $($arg),*)
            }
        }
    };
}

generate_fn_helper!();
generate_fn_helper!(P0);
generate_fn_helper!(P0, P1);
generate_fn_helper!(P0, P1, P2);
generate_fn_helper!(P0, P1, P2, P3);
generate_fn_helper!(P0, P1, P2, P3, P4);
generate_fn_helper!(P0, P1, P2, P3, P4, P5);
generate_fn_helper!(P0, P1, P2, P3, P4, P5, P6);
generate_fn_helper!(P0, P1, P2, P3, P4, P5, P6, P7);
generate_fn_helper!(P0, P1, P2, P3, P4, P5, P6, P7, P8);
generate_fn_helper!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9);
generate_fn_helper!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10);

#[async_trait::async_trait]
pub trait EmulatedFunction<C, R, P> {
    async fn call(&self, core: &mut ArmCore, context: &mut C) -> Result<R>;
}

macro_rules! generate_emulated_function {
    ($($arg: ident),*) => {
        #[async_trait::async_trait]
        impl<Func, C, R, $($arg),*> EmulatedFunction<C, R, ($($arg,)*)> for Func
        where
            Func: for<'a> FnHelper<'a, C, R, ($($arg,)*)> + Sync,
            C: Send,
            $($arg: EmulatedFunctionParam<$arg>),*
        {
            async fn call(&self, core: &mut ArmCore, context: &mut C) -> Result<R> {
                self.do_call(core, context).await
            }
        }
    };
}

generate_emulated_function!();
generate_emulated_function!(P0);
generate_emulated_function!(P0, P1);
generate_emulated_function!(P0, P1, P2);
generate_emulated_function!(P0, P1, P2, P3);
generate_emulated_function!(P0, P1, P2, P3, P4);
generate_emulated_function!(P0, P1, P2, P3, P4, P5);
generate_emulated_function!(P0, P1, P2, P3, P4, P5, P6);
generate_emulated_function!(P0, P1, P2, P3, P4, P5, P6, P7);
generate_emulated_function!(P0, P1, P2, P3, P4, P5, P6, P7, P8);
generate_emulated_function!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9);
generate_emulated_function!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10);

pub trait EmulatedFunctionParam<T> {
    fn get(core: &mut ArmCore, pos: usize) -> T;

    fn read(core: &mut ArmCore, pos: usize) -> u32 {
        core.read_param(pos).unwrap()
    }
}

impl EmulatedFunctionParam<u32> for u32 {
    fn get(core: &mut ArmCore, pos: usize) -> u32 {
        Self::read(core, pos)
    }
}

impl EmulatedFunctionParam<SvcId> for SvcId {
    fn get(core: &mut ArmCore, _: usize) -> SvcId {
        let inner = core.inner.lock();

        SvcId(inner.engine.reg_read(ArmRegister::IP))
    }
}

pub trait ResultWriter<R> {
    fn write(self, core: &mut ArmCore, next_pc: u32) -> Result<()>;
}

impl ResultWriter<u32> for u32 {
    fn write(self, core: &mut ArmCore, next_pc: u32) -> Result<()> {
        core.write_return_value(&[self])?;
        core.set_next_pc(next_pc)?;

        Ok(())
    }
}

impl ResultWriter<i64> for i64 {
    fn write(self, core: &mut ArmCore, next_pc: u32) -> Result<()> {
        core.write_return_value(&[self as u32, (self as u64 >> 32) as u32])?;
        core.set_next_pc(next_pc)
    }
}

impl ResultWriter<()> for () {
    fn write(self, core: &mut ArmCore, next_pc: u32) -> Result<()> {
        core.set_next_pc(next_pc)?;

        Ok(())
    }
}

impl ResultWriter<f64> for f64 {
    fn write(self, core: &mut ArmCore, next_pc: u32) -> Result<()> {
        let bits = self.to_bits();
        core.write_return_value(&[bits as u32, (bits >> 32) as u32])?;
        core.set_next_pc(next_pc)
    }
}

/// A delegated handler has already written its result and continuation.
pub struct AlreadyWritten;

impl ResultWriter<AlreadyWritten> for AlreadyWritten {
    fn write(self, _: &mut ArmCore, _: u32) -> Result<()> {
        Ok(())
    }
}

/// `ResultWriter` that ignores the caller-provided LR and jumps to its own
/// destination. Used by handlers that replace inline code (no real return
/// address) and need to resume execution at a custom PC.
pub struct JumpTo(pub u32);

impl ResultWriter<JumpTo> for JumpTo {
    fn write(self, core: &mut ArmCore, _next_pc: u32) -> Result<()> {
        core.set_next_pc(self.0)
    }
}
