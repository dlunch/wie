use core::mem::{size_of, size_of_val};

use wie_core_arm::ArmCore;
use wie_util::{Result, read_generic};

/// From this index on, a thunk needs a second register to reach the table entry.
const FIRST_TWO_REGISTER_THUNK: u16 = 158;

/// The thunks of the image push the leading arguments to free registers for the table lookup.
pub fn restore_thunk_arguments(core: &mut ArmCore, index: u16) -> Result<()> {
    let mut registers = core.save_context();
    if index < FIRST_TWO_REGISTER_THUNK {
        registers.r0 = read_generic(core, registers.sp)?;
        registers.sp += size_of::<u32>() as u32;
    } else {
        let arguments: [u32; 2] = read_generic(core, registers.sp)?;
        [registers.r0, registers.r1] = arguments;
        registers.sp += size_of_val(&arguments) as u32;
    }
    core.restore_context(&registers);
    Ok(())
}

#[cfg(test)]
mod tests {
    use wie_backend::Options;
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, write_generic};

    use super::restore_thunk_arguments;

    #[test]
    fn restores_the_arguments_that_each_thunk_form_pushed() -> Result<()> {
        let mut core = ArmCore::new(Options::default())?;
        Allocator::init(&mut core)?;
        let stack = Allocator::alloc(&mut core, 12)?;
        write_generic(&mut core, stack, [1u32, 2, 3])?;

        for (index, arguments, pushed_words) in [(157, [1, 20], 1), (158, [1, 2], 2)] {
            let mut registers = core.save_context();
            registers.r0 = 10;
            registers.r1 = 20;
            registers.sp = stack;
            core.restore_context(&registers);

            restore_thunk_arguments(&mut core, index)?;

            let registers = core.save_context();
            assert_eq!([registers.r0, registers.r1], arguments);
            assert_eq!(registers.sp, stack + pushed_words * 4);
        }

        Ok(())
    }
}
