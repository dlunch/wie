pub mod linker;
pub mod literals;

use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use core::mem::{offset_of, size_of};

use bytemuck::Zeroable;
use jvm::{ClassInstance, JavaError, Jvm};
use wipi_types::ktf::{
    java::{JavaClass as RawJavaClass, JavaMethodDefinition as RawJavaMethod},
    mn::interface::{MnImageDispatch, MnInterface, MnPlatform},
};

use wie_core_arm::{Allocator, ArmCore, EmulatedFunction, ResultWriter, SvcId};
use wie_jvm_support::JvmSupport;
use wie_util::{Result, WieError, read_generic, read_null_terminated_string_bytes, write_generic, write_null_terminated_string_bytes};

use crate::runtime::SVC_CATEGORY_MN;

use super::{
    interface::{
        CLASS_INITIALIZED, find_java_method, java_array_new, java_class_load, java_is_instance, java_new, java_throw, java_throw_instance,
        monitor_enter, monitor_exit,
    },
    jvm_support::{JavaClassInstance, JavaMethod, JavaMethodResult, KtfJvmSupport},
};

#[repr(u32)]
enum MnSvcId {
    GetInterface,
    Throw,
    ThrowInstance,
    New,
    NewArray,
    LoadClass,
    GetClass,
    IsInstance,
    GetField,
    InitializeClass,
    GetMethod,
    GetArrayClass,
    NewPrimitiveArray,
    NewMultiArray,
    Call,
    MonitorEnter,
    MonitorExit,
    Safepoint,
}

pub fn register_mn_svc_handler(core: &mut ArmCore, jvm: &Jvm) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_MN, handle_mn_svc, jvm)
}

pub fn make_mn_interface_request(core: &mut ArmCore, ptr_dispatch: u32) -> Result<u32> {
    // Host methods provide a direct Java entry for both call slots.
    let call = core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::Call as u32)?;
    let monitor_enter = core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::MonitorEnter as u32)?;
    let dispatch = MnImageDispatch {
        fn_call_java: call,
        fn_call_native: call,
        fn_class_monitor_enter: monitor_enter,
        fn_monitor_exit: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::MonitorExit as u32)?,
        fn_safepoint: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::Safepoint as u32)?,
        fn_monitor_enter: monitor_enter,
    };
    write_generic(core, ptr_dispatch, dispatch)?;

    let platform = MnPlatform {
        fn_get_interface: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::GetInterface as u32)?,
    };
    let address = Allocator::alloc(core, size_of::<MnPlatform>() as u32)?;
    write_generic(core, address, platform)?;

    Ok(address)
}

async fn handle_mn_svc(core: &mut ArmCore, jvm: &mut Jvm, id: SvcId) -> Result<JavaMethodResult> {
    let (_, lr) = core.read_pc_lr()?;

    match id.0 {
        id if id == MnSvcId::GetInterface as u32 => EmulatedFunction::call(&get_interface, core, &mut ()).await?.write(core, lr),
        id if id == MnSvcId::Throw as u32 => return EmulatedFunction::call(&throw, core, jvm).await,
        id if id == MnSvcId::ThrowInstance as u32 => return EmulatedFunction::call(&throw_instance, core, jvm).await,
        id if id == MnSvcId::New as u32 => EmulatedFunction::call(&java_new, core, jvm).await?.write(core, lr),
        id if id == MnSvcId::NewArray as u32 => EmulatedFunction::call(&java_array_new, core, jvm).await?.write(core, lr),
        id if id == MnSvcId::LoadClass as u32 => EmulatedFunction::call(&load_class, core, jvm).await?.write(core, lr),
        id if id == MnSvcId::GetClass as u32 => EmulatedFunction::call(&get_class, core, &mut ()).await?.write(core, lr),
        id if id == MnSvcId::IsInstance as u32 => EmulatedFunction::call(&java_is_instance, core, jvm).await?.write(core, lr),
        id if id == MnSvcId::GetField as u32 => EmulatedFunction::call(&get_field, core, &mut ()).await?.write(core, lr),
        id if id == MnSvcId::InitializeClass as u32 => EmulatedFunction::call(&initialize_class, core, jvm).await?.write(core, lr),
        id if id == MnSvcId::GetMethod as u32 => EmulatedFunction::call(&get_method, core, &mut ()).await?.write(core, lr),
        id if id == MnSvcId::GetArrayClass as u32 => EmulatedFunction::call(&get_array_class, core, jvm).await?.write(core, lr),
        id if id == MnSvcId::NewPrimitiveArray as u32 => EmulatedFunction::call(&new_primitive_array, core, jvm).await?.write(core, lr),
        id if id == MnSvcId::NewMultiArray as u32 => return EmulatedFunction::call(&new_multi_array, core, jvm).await,
        id if id == MnSvcId::Call as u32 => {
            let mut caller = core.save_context();
            tracing::debug!("MN call({:#x})", caller.r0);
            let method: RawJavaMethod = read_generic(core, caller.r0)?;
            let registers: [u32; 2] = read_generic(core, caller.sp)?;
            [caller.r2, caller.r3] = registers;
            caller.sp += size_of_val(&registers) as u32;
            core.restore_context(&caller);
            return Ok(JavaMethodResult::new(vec![], Some(method.fn_body)));
        }
        id if id == MnSvcId::MonitorEnter as u32 => EmulatedFunction::call(&monitor_enter, core, jvm).await?.write(core, lr),
        id if id == MnSvcId::MonitorExit as u32 => EmulatedFunction::call(&monitor_exit, core, jvm).await?.write(core, lr),
        id if id == MnSvcId::Safepoint as u32 => {
            tracing::debug!("MN safepoint()");
            // ARM execution yields at its instruction budget even across SVC calls.
            Ok(())
        }
        _ => Err(WieError::FatalError(format!("Unknown KTF MN SVC id {}", id.0))),
    }?;

    Ok(JavaMethodResult::new(vec![], None))
}

async fn get_interface(core: &mut ArmCore, _: &mut (), ptr_name: u32, major: u32, minor: u32) -> Result<u32> {
    let name = read_null_terminated_string_bytes(core, ptr_name)?;
    tracing::debug!("MN get_interface({ptr_name:#x}, {}, {})", major as i32, minor as i32);

    if name != b"MNInterface" || major as i32 > 1 || minor as i32 > 0 {
        return Ok(0);
    }

    let mut stub = |id: MnSvcId| core.make_svc_stub(SVC_CATEGORY_MN, id as u32);
    let interface = MnInterface {
        ptr_name,
        fn_throw: stub(MnSvcId::Throw)?,
        fn_throw_instance: stub(MnSvcId::ThrowInstance)?,
        fn_new: stub(MnSvcId::New)?,
        fn_new_array: stub(MnSvcId::NewArray)?,
        fn_load_class: stub(MnSvcId::LoadClass)?,
        fn_get_class: stub(MnSvcId::GetClass)?,
        fn_is_instance: stub(MnSvcId::IsInstance)?,
        fn_get_field: stub(MnSvcId::GetField)?,
        fn_initialize_class: stub(MnSvcId::InitializeClass)?,
        fn_get_method: stub(MnSvcId::GetMethod)?,
        fn_get_array_class: stub(MnSvcId::GetArrayClass)?,
        fn_new_primitive_array: stub(MnSvcId::NewPrimitiveArray)?,
        fn_new_multi_array: stub(MnSvcId::NewMultiArray)?,
        ..MnInterface::zeroed()
    };
    let address = Allocator::alloc(core, size_of::<MnInterface>() as u32)?;
    write_generic(core, address, interface)?;

    Ok(address)
}

async fn throw(core: &mut ArmCore, jvm: &mut Jvm, ptr_class_name: u32, ptr_message: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN throw({ptr_class_name:#x}, {ptr_message:#x})");

    if ptr_message == 0 {
        return java_throw(core, jvm, ptr_class_name, 0).await;
    }

    let class_name = read_null_terminated_string_bytes(core, ptr_class_name)?;
    let message = read_null_terminated_string_bytes(core, ptr_message)?;
    let JavaError::JavaException(exception) = jvm
        .exception(&String::from_utf8_lossy(&class_name), &String::from_utf8_lossy(&message))
        .await;
    JavaMethod::handle_exception(core, jvm, exception).await
}

async fn throw_instance(core: &mut ArmCore, jvm: &mut Jvm, ptr_exception: u32, ptr_message: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN throw_instance({ptr_exception:#x}, {ptr_message:#x})");

    if ptr_exception != 0 {
        return java_throw_instance(core, jvm, ptr_exception, ptr_message).await;
    }

    let exception = match jvm.new_class("java/lang/OutOfMemoryError", "()V", ()).await {
        Ok(exception) => exception,
        Err(error) => return Err(JvmSupport::to_wie_err(jvm, error).await),
    };
    JavaMethod::handle_exception(core, jvm, exception).await
}

async fn load_class(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32, ptr_name: u32) -> Result<u32> {
    tracing::debug!("MN load_class({ptr_class:#x}, {ptr_name:#x})");

    if java_class_load(core, jvm, ptr_class, ptr_name).await? == 0 {
        return Ok(0);
    }

    let name = b"java/lang/NoClassDefFoundError";
    let address = Allocator::alloc(core, (name.len() + 1) as u32)?;
    write_null_terminated_string_bytes(core, address, name)?;
    Ok(address)
}

async fn get_class(core: &mut ArmCore, _: &mut (), ptr_object: u32) -> Result<u32> {
    tracing::debug!("MN get_class({ptr_object:#x})");

    Ok(JavaClassInstance::from_raw(ptr_object, core).class()?.ptr_raw)
}

async fn get_field(core: &mut ArmCore, _: &mut (), ptr_class: u32, ptr_name: u32) -> Result<u32> {
    let name = KtfJvmSupport::read_name(core, ptr_name)?;
    tracing::debug!("MN get_field({ptr_class:#x}, {name})");

    let mut class = KtfJvmSupport::class_from_raw(core, ptr_class);
    loop {
        let field = match class.field(name.name(), name.descriptor(), true)? {
            Some(field) => Some(field),
            None => class.field(name.name(), name.descriptor(), false)?,
        };
        if let Some(field) = field {
            return Ok(field.ptr_raw);
        }

        let Some(parent) = class.parent_class()? else {
            return Ok(0);
        };
        class = parent;
    }
}

async fn get_method(core: &mut ArmCore, _: &mut (), ptr_class: u32, ptr_name: u32) -> Result<u32> {
    let name = KtfJvmSupport::read_name(core, ptr_name)?;
    tracing::debug!("MN get_method({ptr_class:#x}, {name})");

    let class = KtfJvmSupport::class_from_raw(core, ptr_class);
    Ok(find_java_method(&class, name.name(), name.descriptor())
        .await?
        .map_or(0, |method| method.ptr_raw))
}

async fn initialize_class(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32) -> Result<()> {
    tracing::debug!("MN initialize_class({ptr_class:#x})");

    let name = KtfJvmSupport::class_from_raw(core, ptr_class).name()?;
    let class = match jvm.resolve_class(&name).await {
        Ok(class) => class,
        Err(error) => return Err(JvmSupport::to_wie_err(jvm, error).await),
    };
    if let Err(error) = jvm.ensure_initialized(&class).await {
        return Err(JvmSupport::to_wie_err(jvm, error).await);
    }

    let flag_address = ptr_class + offset_of!(RawJavaClass, unk_flag) as u32;
    let flags: u16 = read_generic(core, flag_address)?;
    write_generic(core, flag_address, flags | CLASS_INITIALIZED)
}

async fn get_array_class(core: &mut ArmCore, jvm: &mut Jvm, ptr_element_class: u32) -> Result<u32> {
    tracing::debug!("MN get_array_class({ptr_element_class:#x})");

    let element_name = KtfJvmSupport::class_from_raw(core, ptr_element_class).name()?;
    let array_name = if element_name.starts_with('[') {
        format!("[{element_name}")
    } else {
        format!("[L{element_name};")
    };
    match jvm.resolve_class(&array_name).await {
        Ok(class) => KtfJvmSupport::class_definition_raw(&*class.definition),
        Err(error) => Err(JvmSupport::to_wie_err(jvm, error).await),
    }
}

async fn new_primitive_array(_: &mut ArmCore, jvm: &mut Jvm, element_type: u32, length: u32) -> Result<u32> {
    tracing::debug!("MN new_primitive_array({element_type:#x}, {length})");

    // MN passes the JVM newarray atype code shifted left by two.
    let descriptor = match element_type {
        0x10 => "Z",
        0x14 => "C",
        0x18 => "F",
        0x1c => "D",
        0x20 => "B",
        0x24 => "S",
        0x28 => "I",
        0x2c => "J",
        _ => return Err(WieError::FatalError(format!("Unknown KTF MN primitive array type {element_type:#x}"))),
    };

    match jvm.instantiate_array(descriptor, length as usize).await {
        Ok(array) => Ok(KtfJvmSupport::class_instance_raw(&array)),
        Err(error) => Err(JvmSupport::to_wie_err(jvm, error).await),
    }
}

async fn new_multi_array(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32, dimensions: u32, ptr_lengths: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN new_multi_array({ptr_class:#x}, {dimensions}, {ptr_lengths:#x})");

    let class_name = KtfJvmSupport::class_from_raw(core, ptr_class).name()?;
    let array_rank = class_name.bytes().take_while(|byte| *byte == b'[').count();
    if dimensions == 0 || dimensions as usize > array_rank {
        return Err(WieError::FatalError(format!("Invalid KTF MN array rank {dimensions} for {class_name}")));
    }

    let lengths = (0..dimensions)
        .map(|dimension| read_generic(core, ptr_lengths + dimension * size_of::<u32>() as u32))
        .collect::<Result<Vec<i32>>>()?;
    if lengths.iter().any(|length| *length < 0) {
        let jvm::JavaError::JavaException(exception) = jvm.exception("java/lang/NegativeArraySizeException", "").await;
        return JavaMethod::handle_exception(core, jvm, exception).await;
    }

    match allocate_multi_array(jvm, &class_name[1..], &lengths).await {
        Ok(array) => Ok(JavaMethodResult::new(alloc::vec![KtfJvmSupport::class_instance_raw(&array)], None)),
        Err(jvm::JavaError::JavaException(exception)) => JavaMethod::handle_exception(core, jvm, exception).await,
    }
}

#[async_recursion::async_recursion]
async fn allocate_multi_array(jvm: &Jvm, element_type: &str, lengths: &[i32]) -> jvm::Result<Box<dyn ClassInstance>> {
    let mut array = jvm.instantiate_array(element_type, lengths[0] as usize).await?;
    if lengths.len() > 1 {
        for index in 0..lengths[0] as usize {
            let child = allocate_multi_array(jvm, &element_type[1..], &lengths[1..]).await?;
            jvm.store_array(&mut array, index, [child]).await?;
        }
    }
    Ok(array)
}
