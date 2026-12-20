use alloc::format;
use core::mem::size_of;

use bytemuck::{Pod, Zeroable, pod_read_unaligned};
use elf::{ElfBytes, endian::AnyEndian};

use jvm::Jvm;
use wipi_types::lgt::{InitParam1, InitParam2, InitStruct};

use wie_backend::System;
use wie_core_arm::{Allocator, ArmCore, EmulatedFunction, JumpTo, ResultWriter, SvcId};
use wie_util::{Result, WieError, read_generic, write_generic, write_null_terminated_string_bytes};

use super::{
    SVC_CATEGORY_INIT, SVC_CATEGORY_JAVA_SYSTEM, SVC_CATEGORY_STDLIB, SVC_CATEGORY_WIPIC,
    java::{get_java_interface_method, register_java_system_svc_handler},
    stdlib::register_stdlib_svc_handler,
    svc_ids::{InitSvcId, JavaSystemSvcId},
    wipi_c::register_wipic_svc_handler,
    with_arm_context,
};

fn register_init_svc_handler(core: &mut ArmCore, ptr_jar_path: u32) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_INIT, handle_init_svc, &ptr_jar_path)
}

async fn handle_init_svc(core: &mut ArmCore, ptr_jar_path: &mut u32, id: SvcId) -> Result<JumpTo> {
    let (_, lr) = core.read_pc_lr()?;
    match InitSvcId::try_from(id)? {
        InitSvcId::ImportTable => EmulatedFunction::call(&get_import_table, core, &mut ()).await?.write(core, lr)?,
        InitSvcId::ImportFunction => get_import_function(core, core.read_param(0)?, core.read_param(1)?)
            .await?
            .write(core, lr)?,
        InitSvcId::SetDisplayProperty => EmulatedFunction::call(&super::wipi_c::graphics::set_display_property, core, &mut ())
            .await?
            .write(core, lr)?,
        InitSvcId::ApplicationJarPath => EmulatedFunction::call(&get_application_jar_path, core, ptr_jar_path)
            .await?
            .write(core, lr)?,
    }

    Ok(JumpTo(lr))
}

pub async fn load_native(core: &mut ArmCore, system: &System, jvm: &Jvm, jar_path: &str, data: &[u8]) -> Result<()> {
    let entrypoint = load_executable(core, data)?;
    core.prepare_execution().await?;
    register_wipic_svc_handler(core, system, jvm)?;
    register_stdlib_svc_handler(core, system)?;
    let ptr_jar_path_value = Allocator::alloc(core, (jar_path.len() + 1) as u32)?;
    write_null_terminated_string_bytes(core, ptr_jar_path_value, jar_path.as_bytes())?;
    let ptr_jar_path = Allocator::alloc(core, size_of::<u32>() as u32)?;
    write_generic(core, ptr_jar_path, ptr_jar_path_value)?;
    register_init_svc_handler(core, ptr_jar_path)?;
    register_java_system_svc_handler(core, jvm, ptr_jar_path)?;

    let ptr_init_param_1 = Allocator::alloc(core, size_of::<InitParam1>() as u32)?;
    let ptr_init_param_2 = Allocator::alloc(core, size_of::<InitParam2>() as u32)?;

    let init_param_1 = InitParam1 {
        unk1: [0; 512],
        unk2: [0; 20],
        ptr_init_struct: 0,
    };

    write_generic(core, ptr_init_param_1, init_param_1)?;

    let init_param_2 = InitParam2 {
        fn_get_import_table: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::ImportTable)?,
        fn_get_import_function: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::ImportFunction)?,
        fn_unk3: 0,
        fn_unk4: 0,
    };

    write_generic(core, ptr_init_param_2, init_param_2)?;

    tracing::debug!("ptr_init_param_1: {ptr_init_param_1:#x}");
    tracing::debug!("ptr_init_param_2: {ptr_init_param_2:#x}");

    tracing::debug!("Calling entrypoint {entrypoint:#x}");
    let _: () = core
        .run_function(entrypoint | 1, &[ptr_init_param_1, ptr_init_param_2, 0])
        .await
        .map_err(|error| with_arm_context(core, error))?;

    let init_param_1: InitParam1 = read_generic(core, ptr_init_param_1)?;

    tracing::debug!("InitStruct: {:#x?}", init_param_1.ptr_init_struct);
    let init_struct: InitStruct = read_generic(core, init_param_1.ptr_init_struct)?;

    tracing::debug!("Calling initializer at {:#x}", init_struct.fn_init);
    let _: () = core
        .run_function(init_struct.fn_init, &[])
        .await
        .map_err(|error| with_arm_context(core, error))?;

    Ok(())
}

async fn get_import_table(_core: &mut ArmCore, _: &mut (), import_table: u32) -> Result<u32> {
    tracing::debug!("get_import_table({import_table:#x})");

    Ok(import_table)
}

async fn get_import_function(core: &mut ArmCore, import_table: u32, function_index: u32) -> Result<u32> {
    tracing::debug!("get_import_function({import_table:#x}, {function_index})");

    if import_table == 0x1fb {
        return core.make_svc_stub(SVC_CATEGORY_WIPIC, function_index);
    } else if import_table == 0x64 {
        return get_java_interface_method(core, function_index);
    } else if import_table == 1 && function_index == 0x32 {
        return core.make_svc_stub(SVC_CATEGORY_JAVA_SYSTEM, JavaSystemSvcId::PendingException);
    } else if import_table == 1 {
        return core.make_svc_stub(SVC_CATEGORY_STDLIB, function_index);
    }

    Ok(match (import_table, function_index) {
        (0x1f8, 0x16) => core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::SetDisplayProperty)?,
        (0x1f8, 0x17) => core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::ApplicationJarPath)?,
        (0x1fc, 0x03) => core.make_svc_stub(SVC_CATEGORY_JAVA_SYSTEM, JavaSystemSvcId::Unk1)?,
        (0x1ff, 0x03) => core.make_svc_stub(SVC_CATEGORY_JAVA_SYSTEM, JavaSystemSvcId::Unk2)?,
        (0x201, 0x03) => core.make_svc_stub(SVC_CATEGORY_JAVA_SYSTEM, JavaSystemSvcId::Unk3)?,
        _ => {
            return Err(WieError::FatalError(format!(
                "Unknown import function: {import_table:#x}, {function_index:#x}"
            )));
        }
    })
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RaptorHeader {
    magic: [u8; 4],
    unk1: u32,
    size: u32,
    entry_offset: u32,
    unk2: [u32; 8],
}

fn load_executable(core: &mut ArmCore, data: &[u8]) -> Result<u32> {
    let elf = ElfBytes::<AnyEndian>::minimal_parse(data).map_err(|x| WieError::FatalError(format!("Failed to parse ELF binary.mod: {x}")))?;

    if elf.ehdr.e_machine != elf::abi::EM_ARM {
        return Err(WieError::FatalError(format!("Invalid ELF machine type: {}", elf.ehdr.e_machine)));
    }
    if elf.ehdr.e_type != elf::abi::ET_EXEC {
        return Err(WieError::FatalError(format!("Invalid ELF file type: {}", elf.ehdr.e_type)));
    }
    if elf.ehdr.class != elf::file::Class::ELF32 {
        return Err(WieError::FatalError(format!("Invalid ELF class: {:?}", elf.ehdr.class)));
    }

    let (shdrs_opt, strtab_opt) = elf
        .section_headers_with_strtab()
        .map_err(|x| WieError::FatalError(format!("Failed to read ELF section headers: {x}")))?;
    let shdrs = shdrs_opt.ok_or_else(|| WieError::FatalError("ELF is missing section headers".into()))?;
    let strtab = strtab_opt.ok_or_else(|| WieError::FatalError("ELF is missing section name string table".into()))?;

    let mut entry_offset = None;
    for shdr in shdrs {
        let section_name = strtab
            .get(shdr.sh_name as usize)
            .map_err(|x| WieError::FatalError(format!("Invalid ELF section name index {}: {x}", shdr.sh_name)))?;

        if shdr.sh_addr == 0 && section_name != ".raptor" {
            continue;
        }

        let data = elf
            .section_data(&shdr)
            .map_err(|x| WieError::FatalError(format!("Failed to read ELF section {section_name}: {x}")))?
            .0;

        if section_name == ".raptor" {
            let bytes = data
                .first_chunk::<{ size_of::<RaptorHeader>() }>()
                .ok_or_else(|| WieError::FatalError("Truncated .raptor header".into()))?;
            let header: RaptorHeader = pod_read_unaligned(bytes);
            if header.magic != *b"RAPT" || u32::from_le(header.size) as usize != data.len() {
                return Err(WieError::FatalError("Invalid .raptor record".into()));
            }
            entry_offset = Some(u32::from_le(header.entry_offset) & !1);
        }

        if shdr.sh_addr != 0 {
            tracing::debug!("Section {section_name} at {:x}", shdr.sh_addr);
            // Apps that ran on handsets index tables past the end of .bss, so the memory after it must be readable.
            let trailing_size = if shdr.sh_type == elf::abi::SHT_NOBITS { 0x10000 } else { 0 };
            core.load(data, shdr.sh_addr as u32, shdr.sh_size as usize + trailing_size)?;
        }
    }

    let Some(offset) = entry_offset else {
        return Ok(elf.ehdr.e_entry as u32);
    };
    let loaded = || shdrs.iter().filter(|shdr| shdr.sh_addr != 0);
    let image_base = loaded()
        .map(|shdr| shdr.sh_addr)
        .min()
        .ok_or_else(|| WieError::FatalError("ELF has no loaded sections".into()))?;
    let entry = image_base + u64::from(offset);
    // The bootstrap's first Thumb instruction must lie in loaded code.
    if !loaded()
        .any(|shdr| shdr.sh_flags & u64::from(elf::abi::SHF_EXECINSTR) != 0 && shdr.sh_addr <= entry && entry + 2 <= shdr.sh_addr + shdr.sh_size)
    {
        return Err(WieError::FatalError("RAPT entry outside loaded code".into()));
    }

    Ok(entry as u32)
}

async fn get_application_jar_path(core: &mut ArmCore, ptr_jar_path: &mut u32, _a0: u32, _capacity: u32, path_output: u32) -> Result<u32> {
    let jar_path: u32 = read_generic(core, *ptr_jar_path)?;
    write_generic(core, path_output, jar_path)?;
    Ok(0)
}
