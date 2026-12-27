pub mod execution;
pub mod linker;
pub mod literals;
pub mod loader;
pub mod thread_context;

use alloc::{boxed::Box, format, string::String, sync::Arc, vec, vec::Vec};
use core::mem::{offset_of, size_of};

use bytemuck::Zeroable;
use encoding_rs::EUC_KR;
use jvm::{ClassInstance, JavaError, Jvm, runtime::JavaLangString};
use wipi_types::ktf::{
    java::{JavaClass as RawJavaClass, JavaMethodDefinition as RawJavaMethod},
    mn::interface::{MnImageDispatch, MnInterface, MnPlatform},
};

use wie_core_arm::{Allocator, ArmCore, EmulatedFunction, ResultWriter, SvcId};
use wie_jvm_support::JvmSupport;
use wie_util::{Result, WieError, read_generic, read_null_terminated_string_bytes, write_generic, write_null_terminated_string_bytes};

use crate::runtime::{SVC_CATEGORY_MN, svc_ids::MnSvcId};

use super::{
    interface::{CLASS_INITIALIZED, find_java_method, java_is_instance, java_throw_instance, monitor_enter, monitor_exit},
    jvm_support::{JavaClassInstance, JavaMethod, JavaMethodResult, KtfJvmSupport},
};

use self::execution::run_mn_with_unwind;

const INTERFACE_NAME: &[u8] = b"MNInterface";
const CLASS_NOT_FOUND: &[u8] = b"java/lang/NoClassDefFoundError";

#[derive(Clone)]
struct MnSvcContext {
    jvm: Jvm,
    ptr_interface: u32,
    ptr_class_not_found: u32,
}

pub fn install_mn_platform(core: &mut ArmCore, jvm: &Jvm, ptr_dispatch: u32) -> Result<u32> {
    let ptr_interface = Allocator::alloc(core, size_of::<MnInterface>() as u32)?;
    let ptr_name = Allocator::alloc(core, (INTERFACE_NAME.len() + 1) as u32)?;
    write_null_terminated_string_bytes(core, ptr_name, INTERFACE_NAME)?;
    let ptr_class_not_found = Allocator::alloc(core, (CLASS_NOT_FOUND.len() + 1) as u32)?;
    write_null_terminated_string_bytes(core, ptr_class_not_found, CLASS_NOT_FOUND)?;
    core.register_svc_handler(
        SVC_CATEGORY_MN,
        handle_mn_svc,
        &MnSvcContext {
            jvm: jvm.clone(),
            ptr_interface,
            ptr_class_not_found,
        },
    )?;

    // Host methods provide a direct Java entry for both call slots.
    let call = core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::Call)?;
    let monitor_enter = core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::MonitorEnter)?;
    let dispatch = MnImageDispatch {
        fn_call_java: call,
        fn_call_native: call,
        fn_class_monitor_enter: monitor_enter,
        fn_monitor_exit: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::MonitorExit)?,
        fn_safepoint: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::Safepoint)?,
        fn_monitor_enter: monitor_enter,
    };
    write_generic(core, ptr_dispatch, dispatch)?;

    let interface = MnInterface {
        ptr_name,
        fn_string_operation: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::StringToCString)?,
        fn_throw: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::Throw)?,
        fn_throw_instance: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::ThrowInstance)?,
        fn_new: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::New)?,
        fn_new_array: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::NewArray)?,
        fn_load_class: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::LoadClass)?,
        fn_get_class: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::GetClass)?,
        fn_is_instance: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::IsInstance)?,
        fn_get_field: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::GetField)?,
        fn_initialize_class: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::InitializeClass)?,
        fn_get_method: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::GetMethod)?,
        fn_get_array_class: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::GetArrayClass)?,
        fn_new_primitive_array: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::NewPrimitiveArray)?,
        fn_new_multi_array: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::NewMultiArray)?,
        ..MnInterface::zeroed()
    };
    write_generic(core, ptr_interface, interface)?;

    let platform = MnPlatform {
        fn_get_interface: core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::GetInterface)?,
    };
    let address = Allocator::alloc(core, size_of::<MnPlatform>() as u32)?;
    write_generic(core, address, platform)?;

    Ok(address)
}

async fn handle_mn_svc(core: &mut ArmCore, context: &mut MnSvcContext, id: SvcId) -> Result<JavaMethodResult> {
    let (_, lr) = core.read_pc_lr()?;
    let jvm = &mut context.jvm;

    match MnSvcId::try_from(id)? {
        MnSvcId::GetInterface => EmulatedFunction::call(&get_interface, core, context).await?.write(core, lr),
        MnSvcId::Throw => return EmulatedFunction::call(&throw, core, jvm).await,
        MnSvcId::ThrowInstance => return EmulatedFunction::call(&throw_instance, core, jvm).await,
        MnSvcId::New => return EmulatedFunction::call(&new_object, core, jvm).await,
        MnSvcId::NewArray => return EmulatedFunction::call(&new_array, core, jvm).await,
        MnSvcId::LoadClass => return EmulatedFunction::call(&load_class, core, context).await,
        MnSvcId::GetClass => EmulatedFunction::call(&get_class, core, &mut ()).await?.write(core, lr),
        MnSvcId::IsInstance => EmulatedFunction::call(&java_is_instance, core, jvm).await?.write(core, lr),
        MnSvcId::GetField => EmulatedFunction::call(&get_field, core, &mut ()).await?.write(core, lr),
        MnSvcId::InitializeClass => return EmulatedFunction::call(&initialize_class, core, jvm).await,
        MnSvcId::GetMethod => EmulatedFunction::call(&get_method, core, &mut ()).await?.write(core, lr),
        MnSvcId::GetArrayClass => return EmulatedFunction::call(&get_array_class, core, jvm).await,
        MnSvcId::NewPrimitiveArray => return EmulatedFunction::call(&new_primitive_array, core, jvm).await,
        MnSvcId::NewMultiArray => return EmulatedFunction::call(&new_multi_array, core, jvm).await,
        MnSvcId::Call => return EmulatedFunction::call(&call_method, core, &mut ()).await,
        MnSvcId::MonitorEnter => EmulatedFunction::call(&monitor_enter, core, jvm).await?.write(core, lr),
        MnSvcId::MonitorExit => EmulatedFunction::call(&monitor_exit, core, jvm).await?.write(core, lr),
        MnSvcId::Safepoint => EmulatedFunction::call(&safepoint, core, &mut ()).await,
        MnSvcId::CallNative => return EmulatedFunction::call(&call_native, core, &mut ()).await,
        MnSvcId::StringToCString => EmulatedFunction::call(&string_to_c_string, core, jvm).await?.write(core, lr),
    }?;

    Ok(JavaMethodResult::new(vec![], None))
}

async fn call_method(core: &mut ArmCore, _: &mut (), ptr_method: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN call({ptr_method:#x})");
    let mut caller = core.save_context();
    let method: RawJavaMethod = read_generic(core, ptr_method)?;
    let registers: [u32; 2] = read_generic(core, caller.sp)?;
    [caller.r2, caller.r3] = registers;
    caller.sp += size_of_val(&registers) as u32;
    core.restore_context(&caller);
    Ok(JavaMethodResult::new(vec![], Some(method.fn_body)))
}

async fn call_native(core: &mut ArmCore, _: &mut (), ptr_method: u32, arg0: u32, arg1: u32, arg2: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN call_native({ptr_method:#x}, {arg0:#x}, {arg1:#x}, {arg2:#x})");

    let method: RawJavaMethod = read_generic(core, ptr_method)?;
    let caller = core.save_context();
    // Pushing the register arguments joins them with the ones that the caller left on the stack.
    let arguments = [arg0, arg1, arg2];
    let mut registers = caller;
    registers.sp -= size_of_val(&arguments) as u32;
    write_generic(core, registers.sp, arguments)?;
    core.restore_context(&registers);
    let result = run_mn_with_unwind(core, method.fn_body_native_or_exception_table, &[registers.sp]).await;
    core.restore_context(&caller);

    let result = result?;
    Ok(JavaMethodResult::new(vec![result.result, result.result_high], None))
}

async fn string_to_c_string(core: &mut ArmCore, jvm: &mut Jvm, ptr_string: u32, ptr_buffer: u32, buffer_size: u32) -> Result<()> {
    tracing::debug!("MN string_to_c_string({ptr_string:#x}, {ptr_buffer:#x}, {buffer_size})");

    let string: Arc<dyn ClassInstance> = Arc::new(JavaClassInstance::from_raw(ptr_string, core));
    let string = match JavaLangString::to_rust_string(jvm, &string).await {
        Ok(string) => string,
        Err(error) => return Err(JvmSupport::to_wie_err(jvm, error).await),
    };
    let bytes = EUC_KR.encode(&string).0;
    let length = bytes.len().min(buffer_size as usize - 1);
    write_null_terminated_string_bytes(core, ptr_buffer, &bytes[..length])
}

async fn safepoint(_: &mut ArmCore, _: &mut ()) -> Result<()> {
    tracing::debug!("MN safepoint()");
    // ARM execution yields at its instruction budget even across SVC calls.
    Ok(())
}

async fn get_interface(core: &mut ArmCore, context: &mut MnSvcContext, ptr_name: u32, major: u32, minor: u32) -> Result<u32> {
    let name = read_null_terminated_string_bytes(core, ptr_name)?;
    tracing::debug!("MN get_interface({ptr_name:#x}, {}, {})", major as i32, minor as i32);

    if name != INTERFACE_NAME || major as i32 > 1 || minor as i32 > 0 {
        return Ok(0);
    }

    Ok(context.ptr_interface)
}

async fn throw(core: &mut ArmCore, jvm: &mut Jvm, ptr_class_name: u32, ptr_message: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN throw({ptr_class_name:#x}, {ptr_message:#x})");

    let class_name = read_null_terminated_string_bytes(core, ptr_class_name)?;
    let class_name = String::from_utf8_lossy(&class_name);
    let _frame = jvm.push_native_frame(&[]);
    let exception = if ptr_message == 0 {
        match jvm.new_class(&class_name, "()V", ()).await {
            Ok(exception) | Err(JavaError::JavaException(exception)) => exception,
        }
    } else {
        let message = read_null_terminated_string_bytes(core, ptr_message)?;
        let JavaError::JavaException(exception) = jvm.exception(&class_name, &String::from_utf8_lossy(&message)).await;
        exception
    };
    JavaMethod::handle_exception(core, jvm, exception).await
}

async fn throw_instance(core: &mut ArmCore, jvm: &mut Jvm, ptr_exception: u32, ptr_message: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN throw_instance({ptr_exception:#x}, {ptr_message:#x})");

    if ptr_exception != 0 {
        return java_throw_instance(core, jvm, ptr_exception, ptr_message).await;
    }

    let _frame = jvm.push_native_frame(&[]);
    let exception = match jvm.new_class("java/lang/OutOfMemoryError", "()V", ()).await {
        Ok(exception) | Err(JavaError::JavaException(exception)) => exception,
    };
    JavaMethod::handle_exception(core, jvm, exception).await
}

async fn new_object(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN new_object({ptr_class:#x})");
    let name = KtfJvmSupport::class_from_raw(core, ptr_class).name()?;
    let _frame = jvm.push_native_frame(&[]);
    match jvm.instantiate_class(&name).await {
        Ok(instance) => Ok(JavaMethodResult::new(vec![KtfJvmSupport::class_instance_raw(&instance)], None)),
        Err(JavaError::JavaException(exception)) => JavaMethod::handle_exception(core, jvm, exception).await,
    }
}

async fn new_array(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32, length_word: u32) -> Result<JavaMethodResult> {
    let length = length_word as i32;
    tracing::debug!("MN new_array({ptr_class:#x}, {length})");

    if length < 0 {
        return throw_negative_array_size(core, jvm).await;
    }
    let name = KtfJvmSupport::class_from_raw(core, ptr_class).name()?;
    let _frame = jvm.push_native_frame(&[]);
    match jvm.instantiate_array(&name[1..], length as usize).await {
        Ok(instance) => Ok(JavaMethodResult::new(vec![KtfJvmSupport::class_instance_raw(&instance)], None)),
        Err(JavaError::JavaException(exception)) => JavaMethod::handle_exception(core, jvm, exception).await,
    }
}

async fn load_class(core: &mut ArmCore, context: &mut MnSvcContext, ptr_class: u32, ptr_name: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN load_class({ptr_class:#x}, {ptr_name:#x})");
    let bytes = read_null_terminated_string_bytes(core, ptr_name)?;
    let name = String::from_utf8_lossy(&bytes);
    let jvm = &context.jvm;
    let _frame = jvm.push_native_frame(&[]);
    let status = match jvm.resolve_class(&name).await {
        Ok(class) => {
            write_generic(core, ptr_class, KtfJvmSupport::class_definition_raw(&*class.definition)?)?;
            0
        }
        Err(JavaError::JavaException(exception)) => {
            if !jvm.is_instance(&*exception, "java/lang/NoClassDefFoundError") && !jvm.is_instance(&*exception, "java/lang/ClassNotFoundException") {
                return JavaMethod::handle_exception(core, jvm, exception).await;
            }
            context.ptr_class_not_found
        }
    };
    Ok(JavaMethodResult::new(vec![status], None))
}

pub fn read_symbol(core: &ArmCore, ptr_symbols: u32, tagged_reference: u32) -> Result<String> {
    let ptr_name = read_generic(core, ptr_symbols + (tagged_reference >> 1) * size_of::<u32>() as u32)?;
    let bytes = read_null_terminated_string_bytes(core, ptr_name)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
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

async fn initialize_class(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN initialize_class({ptr_class:#x})");

    let name = KtfJvmSupport::class_from_raw(core, ptr_class).name()?;
    let class = match jvm.resolve_class(&name).await {
        Ok(class) => class,
        Err(JavaError::JavaException(exception)) => return JavaMethod::handle_exception(core, jvm, exception).await,
    };
    if let Err(JavaError::JavaException(exception)) = jvm.ensure_initialized(&class).await {
        return JavaMethod::handle_exception(core, jvm, exception).await;
    }

    let flag_address = ptr_class + offset_of!(RawJavaClass, unk_flag) as u32;
    let flags: u16 = read_generic(core, flag_address)?;
    write_generic(core, flag_address, flags | CLASS_INITIALIZED)?;
    Ok(JavaMethodResult::new(vec![], None))
}

async fn get_array_class(core: &mut ArmCore, jvm: &mut Jvm, ptr_element_class: u32) -> Result<JavaMethodResult> {
    tracing::debug!("MN get_array_class({ptr_element_class:#x})");

    let element_name = KtfJvmSupport::class_from_raw(core, ptr_element_class).name()?;
    let array_name = if element_name.starts_with('[') {
        format!("[{element_name}")
    } else {
        format!("[L{element_name};")
    };
    match jvm.resolve_class(&array_name).await {
        Ok(class) => Ok(JavaMethodResult::new(
            vec![KtfJvmSupport::class_definition_raw(&*class.definition)?],
            None,
        )),
        Err(JavaError::JavaException(exception)) => JavaMethod::handle_exception(core, jvm, exception).await,
    }
}

async fn new_primitive_array(core: &mut ArmCore, jvm: &mut Jvm, element_type: u32, length_word: u32) -> Result<JavaMethodResult> {
    let length = length_word as i32;
    tracing::debug!("MN new_primitive_array({element_type:#x}, {length})");

    if length < 0 {
        return throw_negative_array_size(core, jvm).await;
    }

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

    let _frame = jvm.push_native_frame(&[]);
    match jvm.instantiate_array(descriptor, length as usize).await {
        Ok(instance) => Ok(JavaMethodResult::new(vec![KtfJvmSupport::class_instance_raw(&instance)], None)),
        Err(JavaError::JavaException(exception)) => JavaMethod::handle_exception(core, jvm, exception).await,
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
        return throw_negative_array_size(core, jvm).await;
    }

    let _frame = jvm.push_native_frame(&[]);
    match allocate_multi_array(jvm, &class_name[1..], &lengths).await {
        Ok(instance) => Ok(JavaMethodResult::new(vec![KtfJvmSupport::class_instance_raw(&instance)], None)),
        Err(JavaError::JavaException(exception)) => JavaMethod::handle_exception(core, jvm, exception).await,
    }
}

async fn throw_negative_array_size(core: &mut ArmCore, jvm: &Jvm) -> Result<JavaMethodResult> {
    let JavaError::JavaException(exception) = jvm.exception("java/lang/NegativeArraySizeException", "").await;
    JavaMethod::handle_exception(core, jvm, exception).await
}

#[async_recursion::async_recursion]
async fn allocate_multi_array(jvm: &Jvm, element_type: &str, lengths: &[i32]) -> jvm::Result<Arc<dyn ClassInstance>> {
    let array = jvm.instantiate_array(element_type, lengths[0] as usize).await?;
    if lengths.len() > 1 {
        for index in 0..lengths[0] as usize {
            let child = allocate_multi_array(jvm, &element_type[1..], &lengths[1..]).await?;
            jvm.store_array(&array, index, [child]).await?;
        }
    }
    Ok(array)
}
