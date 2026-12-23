mod context;
pub mod interface;
mod method_table;

use alloc::format;

use bytemuck::Contiguous;
use jvm::Jvm;

use wie_backend::System;
use wie_core_arm::{ArmCore, SvcId};
use wie_util::{Result, WieError};

use crate::native::{SVC_CATEGORY_WIPIC, svc_ids::WIPICTableId};
use context::SktWIPICContext;

async fn handle_wipic_svc(core: &mut ArmCore, (system, jvm): &mut (System, Jvm), id: SvcId) -> Result<()> {
    let _frame = jvm.push_native_frame(&[]);
    let table_id =
        WIPICTableId::from_integer(id.0 >> 16).ok_or_else(|| WieError::Unimplemented(format!("Unknown SKT WIPIC table {}", id.0 >> 16)))?;
    let function_id = id.0 as u16;
    let (_, lr) = core.read_pc_lr()?;
    let body = method_table::get_method_body(table_id, function_id)
        .ok_or_else(|| WieError::Unimplemented(format!("Unknown SKT WIPIC SVC id {:#x}", id.0)))?;
    let mut args = [0; 9];
    for (index, arg) in args.iter_mut().enumerate() {
        *arg = core.read_param(index)?;
    }
    let mut context = SktWIPICContext {
        core: core.clone(),
        system: system.clone(),
        jvm: jvm.clone(),
    };
    let result = body.call(&mut context, &args).await?;
    core.write_return_value(&result.results)?;
    core.set_next_pc(lr)
}

pub fn register_wipic_svc_handler(core: &mut ArmCore, system: &System, jvm: &Jvm) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_WIPIC, handle_wipic_svc, &(system.clone(), jvm.clone()))
}

#[cfg(test)]
mod tests {
    use crate::native::{SktTaskRunner, stdlib};
    use alloc::boxed::Box;
    use core::mem::offset_of;
    use wie_core_arm::Allocator;
    use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation};
    use wie_util::{ByteWrite, read_generic};
    use wipi_types::skt::wipic::{ApiLinkTable, KnlApiLinkTable};
    use wipi_types::wipic::WIPICError;

    use test_utils::TestPlatform;
    use wie_backend::{NextTick, Options, RunningApp};

    use super::*;

    #[test]
    fn platform_version_checks_the_callers_buffer() -> Result<()> {
        let mut core = ArmCore::new(Options::default())?;
        let system = RunningApp::new(System::new(Box::new(TestPlatform::new()), "", "", SktTaskRunner { core: core.clone() }));
        Allocator::init(&mut core)?;
        let root = Allocator::alloc(&mut core, size_of::<ApiLinkTable>() as u32)?;
        let output = Allocator::alloc(&mut core, 7)?;
        core.write_bytes(output, &[0xff; 7])?;

        let mut core_clone = core.clone();
        let system_clone = system.clone();
        system.spawn(async move || {
            let jvm = JvmSupport::new_jvm(&system_clone, None, Box::new([]), &[], RustJavaJvmImplementation).await?;
            register_wipic_svc_handler(&mut core_clone, &system_clone, &jvm)?;
            stdlib::register_stdlib_svc_handler(&mut core_clone, &system_clone)?;
            interface::install_wipic_interfaces(&mut core_clone, root)?;
            let kernel: u32 = read_generic(&core_clone, root + offset_of!(ApiLinkTable, kernel) as u32)?;
            let query: u32 = read_generic(&core_clone, kernel + offset_of!(KnlApiLinkTable, common.get_platform_version) as u32)?;
            for (ptr, size, error) in [(0, 6, WIPICError::Invalid), (output, 5, WIPICError::InsufficientBufferSize)] {
                assert_eq!(core_clone.run_function::<u32>(query, &[ptr, size]).await?, error as u32);
            }
            assert_eq!(read_generic::<[u8; 7], _>(&core_clone, output)?, [0xff; 7]);
            assert_eq!(core_clone.run_function::<u32>(query, &[output, 6]).await?, 0);
            Ok(())
        });
        while matches!(system.tick()?, NextTick::Ready) {}
        assert_eq!(&read_generic::<[u8; 7], _>(&core, output)?, b"2.0.0\0\xff");
        Ok(())
    }
}
