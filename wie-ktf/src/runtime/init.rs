use alloc::vec::Vec;

use jvm::Jvm;

use wie_backend::System;
use wie_core_arm::ArmCore;
use wie_util::Result;

use super::{
    image::{ClientBin, map_client_bin},
    java::{mn::loader::load_mn, self_relocating::load_self_relocating},
};

pub async fn load_native(
    core: &mut ArmCore,
    system: &System,
    jvm: &Jvm,
    filename: &str,
    data: Vec<u8>,
    ptr_class_base: u32,
    ptr_current_jvm_thread_context: u32,
) -> Result<u32> {
    let mut binary = ClientBin::parse(filename, data)?;
    map_client_bin(core, &mut binary)?;
    core.prepare_execution().await?;

    match &binary.mn {
        None => load_self_relocating(core, system, jvm, &binary, ptr_class_base, ptr_current_jvm_thread_context).await,
        Some(layout) => {
            load_mn(core, system, jvm, &binary.data[..layout.image_offset]).await?;
            Ok(0)
        }
    }
}
