use alloc::{format, string::String};
use core::mem::{offset_of, size_of};

use jvm::Jvm;

use wie_backend::System;
use wie_core_arm::{Allocator, ArmCore, EmulatedFunction, ResultWriter, SvcId};
use wie_jvm_support::JvmSupport;
use wie_util::{Result, WieError, read_generic, read_null_terminated_string_bytes, write_generic};

use wipi_types::ktf::{
    ExeInterface, ExeInterfaceFunctions, InitParam0, InitParam3, InitParam4, WipiExe,
    mn::{MnImageDescriptor, MnImageHeader},
};

use crate::{
    adf::{ClientBin, ClientBinLayout},
    emulator::IMAGE_BASE,
    runtime::{
        SVC_CATEGORY_INIT,
        java::{
            interface::{get_wipi_jb_interface, java_array_new, java_class_load, java_is_instance, java_new, java_throw, java_throw_instance},
            jvm_support::{CLASS_AREA_BASE, KtfJvmSupport, KtfJvmSupportContext, SUPPORT_CONTEXT_BASE},
            mn::{linker::link_classes, literals::link_string_literals, make_mn_interface_request, register_mn_svc_handler},
        },
        svc_ids::InitSvcId,
        wipi_c::{
            interface::{get_user_memory_interface, get_wipic_knl_interface},
            register_wipic_svc_handler,
        },
        with_arm_context,
    },
};

pub fn register_init_svc_handler(core: &mut ArmCore, jvm: &Jvm) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_INIT, handle_init_svc, jvm)
}

async fn handle_init_svc(core: &mut ArmCore, jvm: &mut Jvm, id: SvcId) -> Result<()> {
    let (_, lr) = core.read_pc_lr()?;

    match InitSvcId::try_from(id)? {
        InitSvcId::GetInterface => get_interface(core, core.read_param(0)?).await?.write(core, lr),
        InitSvcId::JavaThrow => EmulatedFunction::call(&java_throw, core, jvm).await?.write(core, lr),
        InitSvcId::JavaThrowInstance => EmulatedFunction::call(&java_throw_instance, core, jvm).await?.write(core, lr),
        InitSvcId::JavaIsInstance => EmulatedFunction::call(&java_is_instance, core, jvm).await?.write(core, lr),
        InitSvcId::JavaNew => EmulatedFunction::call(&java_new, core, jvm).await?.write(core, lr),
        InitSvcId::JavaArrayNew => EmulatedFunction::call(&java_array_new, core, jvm).await?.write(core, lr),
        InitSvcId::JavaClassLoad => EmulatedFunction::call(&java_class_load, core, jvm).await?.write(core, lr),
        InitSvcId::Alloc => EmulatedFunction::call(&alloc, core, &mut ()).await?.write(core, lr),
        InitSvcId::VisitGcRoot => Err(WieError::FatalError("Root callback outside garbage collection".into())),
    }
}

pub fn map_client_bin(core: &mut ArmCore, binary: &mut ClientBin) -> Result<usize> {
    let image_offset = match binary.layout {
        ClientBinLayout::SelfRelocating => 0,
        ClientBinLayout::Mn { image_offset, .. } => image_offset,
    };
    let (header, image) = binary.data.split_at_mut(image_offset);
    let size = image.len() as u64 + u64::from(binary.bss_size);
    if size > u64::from(CLASS_AREA_BASE - IMAGE_BASE) {
        return Err(WieError::FatalError("KTF native image overlaps the JVM class area".into()));
    }

    if let ClientBinLayout::Mn { got_start, .. } = binary.layout {
        if !got_start.is_multiple_of(size_of::<u32>()) {
            return Err(WieError::FatalError("Unaligned KTF MN GOT".into()));
        }
        let (body, got) = image.split_at_mut(got_start);
        let mut next_offset = 0;
        for word in header[size_of::<MnImageHeader>()..].as_chunks::<{ size_of::<u32>() }>().0 {
            let offset = u32::from_le_bytes(*word) as usize;
            if !offset.is_multiple_of(size_of::<u32>()) || offset < next_offset {
                return Err(WieError::FatalError(format!("Invalid KTF relocation location {offset:#x}")));
            }
            let Some(word) = body.get_mut(offset..).and_then(|tail| tail.first_chunk_mut()) else {
                return Err(WieError::FatalError(format!("Invalid KTF relocation location {offset:#x}")));
            };
            next_offset = offset + size_of::<u32>();
            relocate_word(word, size)?;
        }
        for word in got.as_chunks_mut::<{ size_of::<u32>() }>().0 {
            if u32::from_le_bytes(*word) != 0 {
                relocate_word(word, size)?;
            }
        }
    }

    core.load(image, IMAGE_BASE, size as usize)?;
    Ok(size as usize)
}

fn relocate_word(word: &mut [u8; size_of::<u32>()], image_size: u64) -> Result<()> {
    let value = u32::from_le_bytes(*word);
    let address = IMAGE_BASE
        .checked_add(value)
        .filter(|_| u64::from(value) <= image_size)
        .ok_or_else(|| WieError::FatalError(format!("Invalid KTF relocation target {value:#x}")))?;
    *word = address.to_le_bytes();
    Ok(())
}

pub async fn load_native(
    core: &mut ArmCore,
    system: &System,
    jvm: &Jvm,
    mut binary: ClientBin,
    ptr_class_base: u32,
    ptr_current_jvm_thread_context: u32,
) -> Result<u32> {
    map_client_bin(core, &mut binary)?;
    core.prepare_execution().await?;

    if let ClientBinLayout::Mn { image_offset, .. } = binary.layout {
        let image: MnImageDescriptor = read_generic(core, IMAGE_BASE)?;
        KtfJvmSupport::set_mn_thread_context_slot(core, IMAGE_BASE + offset_of!(MnImageDescriptor, marker1) as u32)?;
        tracing::debug!("Loaded MN image at {IMAGE_BASE:#x}, entry {:#x}", image.fn_entry);
        register_mn_svc_handler(core, jvm)?;
        let ptr_platform = make_mn_interface_request(core, image.ptr_dispatch)?;
        let result = core
            .run_function::<u32>(image.fn_entry, &[ptr_platform])
            .await
            .map_err(|error| with_arm_context(core, error))?;
        if result != 0 {
            return Err(WieError::FatalError(format!("MN entry failed with code {result:#x}")));
        }
        link_classes(core, jvm, image).await?;
        link_string_literals(core, jvm, image, &binary.data[size_of::<MnImageHeader>()..image_offset]).await?;
        return Ok(0);
    }

    let bss_size = binary.bss_size;
    register_wipic_svc_handler(core, system, jvm)?;
    register_init_svc_handler(core, jvm)?;

    tracing::debug!("Loaded at {IMAGE_BASE:#x}, size {:#x}, bss {bss_size:#x}", binary.data.len());

    let ptr_wipi_exe = core
        .run_function(IMAGE_BASE + 1, &[bss_size])
        .await
        .map_err(|error| with_arm_context(core, error))?;
    tracing::debug!("Got wipi_exe {ptr_wipi_exe:#x}");

    let ptr_param_0 = Allocator::alloc(core, size_of::<InitParam0>() as u32)?;
    write_generic(core, ptr_param_0, InitParam0 { safepoint_requested: 0 })?;

    let mut primitive_array_classes = [0; 8];
    for (ptr_class, name) in primitive_array_classes.iter_mut().zip(["[Z", "[C", "[F", "[D", "[B", "[S", "[I", "[J"]) {
        let class = match jvm.resolve_class(name).await {
            Ok(x) => x,
            Err(x) => return Err(JvmSupport::to_wie_err(jvm, x).await),
        };
        *ptr_class = KtfJvmSupport::class_definition_raw(&*class.definition)?;
    }
    let [boolean, char, float, double, byte, short, int, long] = primitive_array_classes;

    let param_3 = InitParam3 {
        unk1: 0,
        unk2: 0,
        unk3: 0,
        unk4: 0,
        boolean,
        char,
        float,
        double,
        byte,
        short,
        int,
        long,
    };

    let ptr_param_3 = Allocator::alloc(core, size_of::<InitParam3>() as u32)?;
    write_generic(core, ptr_param_3, param_3)?;

    let param_4 = InitParam4 {
        fn_get_interface: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::GetInterface)?,
        fn_java_throw: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::JavaThrow)?,
        fn_java_throw_instance: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::JavaThrowInstance)?,
        unk2: 0,
        fn_java_is_instance: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::JavaIsInstance)?,
        fn_java_new: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::JavaNew)?,
        fn_java_array_new: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::JavaArrayNew)?,
        fn_visit_gc_root: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::VisitGcRoot)?,
        fn_java_class_load: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::JavaClassLoad)?,
        unk7: 0,
        unk8: 0,
        fn_alloc: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::Alloc)?,
    };

    let ptr_param_4 = Allocator::alloc(core, size_of::<InitParam4>() as u32)?;
    write_generic(core, ptr_param_4, param_4)?;

    let wipi_exe: WipiExe = read_generic(core, ptr_wipi_exe)?;
    let exe_interface: ExeInterface = read_generic(core, wipi_exe.ptr_exe_interface)?;
    let exe_interface_functions: ExeInterfaceFunctions = read_generic(core, exe_interface.ptr_functions)?;

    tracing::debug!("Call init at {:#x}", exe_interface_functions.fn_init);
    let result = core
        .run_function::<u32>(
            exe_interface_functions.fn_init,
            &[ptr_param_0, ptr_current_jvm_thread_context, ptr_class_base, ptr_param_3, ptr_param_4],
        )
        .await
        .map_err(|error| with_arm_context(core, error))?;

    if result != 0 {
        return Err(WieError::FatalError(format!("Init failed with code {result:#x}")));
    }

    // call init
    let result = core
        .run_function::<u32>(wipi_exe.fn_init, &[])
        .await
        .map_err(|error| with_arm_context(core, error))?;
    if result != 0 {
        return Err(WieError::FatalError(format!("wipi init failed with code {result:#x}")));
    }

    // The enclosing JVM frame roots initialization objects until the native tables are ready.
    write_generic(
        core,
        SUPPORT_CONTEXT_BASE + offset_of!(KtfJvmSupportContext, ptr_visit_gc_root) as u32,
        wipi_exe.fn_visit_gc_roots,
    )?;

    Ok(exe_interface.ptr_functions)
}

async fn get_interface(core: &mut ArmCore, ptr_name: u32) -> Result<u32> {
    tracing::trace!("get_interface({ptr_name:#x})");

    let name = String::from_utf8(read_null_terminated_string_bytes(core, ptr_name)?).unwrap();

    match name.as_str() {
        "MXUserMemInterf" => get_user_memory_interface(core),
        "WIPIC_knlInterface" => get_wipic_knl_interface(core),
        "WIPI_JBInterface" => get_wipi_jb_interface(core),
        _ => {
            tracing::warn!("Unknown {name}");

            Ok(0)
        }
    }
}

async fn alloc(core: &mut ArmCore, _: &mut (), a0: u32) -> Result<u32> {
    tracing::trace!("alloc({a0})");

    Allocator::alloc(core, a0)
}
