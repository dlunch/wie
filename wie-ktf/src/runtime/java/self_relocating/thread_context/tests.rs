use alloc::{boxed::Box, sync::Arc, vec};
use core::{
    mem::{offset_of, size_of},
    sync::atomic::{AtomicBool, Ordering},
};

use bytemuck::Zeroable;
use jvm::{ClassInstance, JavaValue, Jvm};
use jvm_types::MethodAccessFlags;
use test_utils::{TestClock, TestPlatform};
use wipi_types::ktf::{
    java::{
        JavaExceptionHandler as RawJavaExceptionHandler, JavaMethodDefinition as RawJavaMethod,
        JavaMethodExceptionTableEntry as RawJavaMethodExceptionTableEntry, WIPIJBInterface,
    },
    mn::{
        context::{MnExceptionFrame, MnExceptionFrameHeader, MnThreadContext},
        interface::{MnInterface, MnPlatform},
    },
};

use wie_backend::{DefaultTaskRunner, System};
use wie_core_arm::{Allocator, ArmCore, ArmCoreContext, EmulatedFunction, ResultWriter};
use wie_jvm_support::native::encode_method_arguments;
use wie_util::{Result, WieError, read_generic, write_generic, write_null_terminated_string_bytes};

use crate::runtime::{
    image::IMAGE_BASE,
    java::{
        interface::{get_wipi_jb_interface, java_throw_instance},
        jvm_support::{
            JavaClassDefinition, JavaClassInstance, JavaMethod, JavaMethodResult, JavaValueCodec, KtfJvmSupport, KtfJvmSupportContext,
            SUPPORT_CONTEXT_BASE, test::init_jvm,
        },
        mn::{
            install_mn_platform,
            thread_context::{MN_NATIVE_STACK_SIZE, set_current_mn_thread_context},
        },
    },
};

use super::{KtfJvmThreadContext, current_thread_context};

#[test]
fn test_native_method_entry_points() -> Result<()> {
    struct ReturnWords([u32; 2]);

    impl wie_core_arm::RunFunctionResult<ReturnWords> for ReturnWords {
        fn get(core: &ArmCore) -> Self {
            Self([core.read_param(0).unwrap(), core.read_param(1).unwrap()])
        }
    }

    async fn store_native_result(core: &mut ArmCore, _: &mut ()) -> Result<u32> {
        let thread_context = current_thread_context(core)?;
        write_generic(core, thread_context + offset_of!(KtfJvmThreadContext, native_result_type) as u32, 2u32)?;
        write_generic(core, thread_context + offset_of!(KtfJvmThreadContext, native_result) as u32, 75u32)?;
        Ok(0x2b1c)
    }

    let clock = TestClock::new();
    clock.set(0x12345678_9abcdef0);
    let system = System::new(Box::new(TestPlatform::with_clock(clock.clone())), "", "", DefaultTaskRunner);
    let done = Arc::new(AtomicBool::new(false));
    let done_clone = done.clone();
    let system_clone = system.clone();
    system.spawn(async move || {
        let (jvm, mut core) = init_jvm(&system_clone).await?;
        let runtime = jvm.new_class("java/lang/Runtime", "()V", ()).await.unwrap();
        let pi: f64 = jvm.get_static_field("java/lang/Math", "PI", "D").await.unwrap();
        assert_eq!(pi, core::f64::consts::PI);
        let mut source = jvm.instantiate_array("I", 4).await.unwrap();
        let mut destination = jvm.instantiate_array("I", 4).await.unwrap();
        jvm.store_array(&mut source, 0, vec![11i32, 22, 33, 44]).await.unwrap();

        for (class_name, name, descriptor, is_static, args, expected) in [
            (
                "java/lang/Runtime",
                "totalMemory",
                "()J",
                false,
                vec![JavaValue::from(runtime)],
                vec![0x100000, 0],
            ),
            ("java/lang/System", "currentTimeMillis", "()J", true, vec![], vec![0x9abcdef0, 0x12345678]),
            (
                "java/lang/System",
                "arraycopy",
                "(Ljava/lang/Object;ILjava/lang/Object;II)V",
                true,
                vec![source.into(), 1.into(), destination.clone().into(), 0.into(), 2.into()],
                vec![0],
            ),
        ] {
            let class = jvm.resolve_class(class_name).await.unwrap();
            let class = class.definition.as_any().downcast_ref::<JavaClassDefinition>().unwrap();
            let method = class.method(name, descriptor, is_static)?.unwrap();
            let raw: RawJavaMethod = read_generic(&core, method.ptr_raw)?;
            assert!(MethodAccessFlags::from_bits_truncate(raw.access_flags).contains(MethodAccessFlags::NATIVE));
            assert_ne!(raw.fn_body, 0);
            assert_ne!(raw.fn_body_native_or_exception_table, 0);
            assert_ne!(raw.fn_body, raw.fn_body_native_or_exception_table);

            for native_entry in [false, true] {
                jvm.store_array(&mut destination, 0, vec![0i32; 4]).await.unwrap();
                let codec = JavaValueCodec::new(&core);
                let actual = if native_entry {
                    let result = method.run(args.clone().into_boxed_slice()).await?;
                    encode_method_arguments(&codec, &[result])
                } else {
                    let mut params = vec![0];
                    params.extend(encode_method_arguments(&codec, &args));
                    let result = core.run_function::<ReturnWords>(raw.fn_body, &params).await?;
                    result.0[..expected.len()].to_vec()
                };
                assert_eq!(actual, expected, "{name}, native_entry={native_entry}");
                if name == "arraycopy" {
                    assert_eq!(jvm.load_array::<i32>(&destination, 0, 4).await.unwrap(), vec![22, 33, 0, 0]);
                }
            }

            if name == "currentTimeMillis" {
                let ptr_interface = get_wipi_jb_interface(&mut core)?;
                let interface: WIPIJBInterface = read_generic(&core, ptr_interface)?;
                let ptr_data = Allocator::alloc(&mut core, 8)?;
                let result: u32 = core
                    .run_function(interface.fn_call_native, &[raw.fn_body_native_or_exception_table, ptr_data])
                    .await?;
                assert_eq!(result, ptr_data);
                let words: [u32; 2] = read_generic(&core, ptr_data)?;
                assert_eq!(words.to_vec(), expected);
            }

            if name == "arraycopy" {
                core.load(&[0x55, 0x24, 0x00, 0xe8], 0x10000, 0x1000)?; // movs r4, #0x55; undefined
                let mut faulting_method = raw;
                faulting_method.fn_body_native_or_exception_table = 0x10001;
                write_generic(&mut core, method.ptr_raw, faulting_method)?;
                let result = method.run(args.into_boxed_slice()).await;
                let Err(WieError::FatalError(message)) = result else {
                    panic!("Expected an ARM instruction fault");
                };
                assert!(message.contains("Undefined instruction at 0x10002"), "{message}");
                assert!(message.contains("R4: 0x55"), "{message}");
                assert_eq!(core.save_context().r4, 0x55);
                write_generic(&mut core, method.ptr_raw, raw)?;
            }
        }

        // A native body may store its result in the thread context and leave r0 unrelated.
        core.register_svc_handler(5, store_native_result, &())?;
        let body = core.make_svc_stub(5, 0u32)?;
        let ptr_interface = get_wipi_jb_interface(&mut core)?;
        let interface: WIPIJBInterface = read_generic(&core, ptr_interface)?;
        let ptr_data = Allocator::alloc(&mut core, 8)?;
        let result: u32 = core.run_function(interface.fn_call_native, &[body, ptr_data]).await?;
        let value: u32 = read_generic(&core, result)?;
        assert_eq!(value, 75);
        let thread_context: KtfJvmThreadContext = read_generic(&core, current_thread_context(&core)?)?;
        assert_eq!(thread_context.native_result_type, 0);

        done_clone.store(true, Ordering::Relaxed);
        clock.advance(16);
        Ok(())
    });

    while !done.load(Ordering::Relaxed) {
        system.tick()?;
    }
    Ok(())
}

#[test]
fn test_exception_class_matches_raw_class_and_vtable() -> Result<()> {
    async fn throw_from_nested_call(core: &mut ArmCore, (jvm, ptr_exception): &mut (Jvm, u32)) -> Result<JavaMethodResult> {
        let mut context = core.save_context();
        context.r4 = 0x99;
        core.restore_context(&context);
        let exception = Box::new(JavaClassInstance::from_raw(*ptr_exception, core));
        JavaMethod::handle_exception(core, jvm, exception).await
    }

    async fn throw_instance(core: &mut ArmCore, jvm: &mut Jvm) -> Result<JavaMethodResult> {
        EmulatedFunction::call(&java_throw_instance, core, jvm).await
    }

    let system = System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner);

    let done = Arc::new(AtomicBool::new(false));

    let done_clone = done.clone();
    let system_clone = system.clone();
    system.spawn(async move || {
        let (jvm, mut core) = init_jvm(&system_clone).await?;

        let exception = jvm.new_class("java/lang/NullPointerException", "()V", ()).await.unwrap();
        let null_pointer_class = jvm
            .resolve_class("java/lang/NullPointerException")
            .await
            .unwrap()
            .definition
            .as_any()
            .downcast_ref::<JavaClassDefinition>()
            .unwrap()
            .clone();
        let runtime_exception_class = jvm
            .resolve_class("java/lang/RuntimeException")
            .await
            .unwrap()
            .definition
            .as_any()
            .downcast_ref::<JavaClassDefinition>()
            .unwrap()
            .clone();
        let illegal_argument_class = jvm
            .resolve_class("java/lang/IllegalArgumentException")
            .await
            .unwrap()
            .definition
            .as_any()
            .downcast_ref::<JavaClassDefinition>()
            .unwrap()
            .clone();

        assert!(JavaMethod::exception_class_matches(&core, &jvm, &*exception, 0)?);
        assert!(JavaMethod::exception_class_matches(&core, &jvm, &*exception, null_pointer_class.ptr_raw)?);
        assert!(JavaMethod::exception_class_matches(
            &core,
            &jvm,
            &*exception,
            null_pointer_class.ptr_vtable()?
        )?);
        assert!(JavaMethod::exception_class_matches(
            &core,
            &jvm,
            &*exception,
            runtime_exception_class.ptr_vtable()?
        )?);
        assert!(!JavaMethod::exception_class_matches(
            &core,
            &jvm,
            &*exception,
            illegal_argument_class.ptr_vtable()?
        )?);

        let ptr_exception = KtfJvmSupport::class_instance_raw(&exception);
        let result = JavaMethod::handle_exception(&mut core, &jvm, exception).await;
        assert!(matches!(result, Err(WieError::JavaException(ptr)) if ptr == ptr_exception));

        core.map(0x10000, 0x1000)?;
        write_generic(
            &mut core,
            0x10000,
            RawJavaMethod {
                fn_body_native_or_exception_table: 0x10100,
                exception_table_count: 1,
                ..RawJavaMethod::zeroed()
            },
        )?;
        write_generic(&mut core, 0x10100, 0x10120u32)?;
        write_generic(
            &mut core,
            0x10120,
            RawJavaMethodExceptionTableEntry {
                from_pc: 1,
                to_pc: 2,
                target: 3,
                ptr_class: runtime_exception_class.ptr_raw,
            },
        )?;
        write_generic(
            &mut core,
            0x10200,
            RawJavaExceptionHandler {
                ptr_method: 0x10000,
                current_pc: 1,
                ptr_exception_class_instance: 0xdeadbeef,
                ptr_functions: 0x10300,
                ..RawJavaExceptionHandler::zeroed()
            },
        )?;
        write_generic(&mut core, 0x10304, 0x10401u32)?;
        let thread_context = current_thread_context(&core)?;
        write_generic(
            &mut core,
            thread_context + offset_of!(KtfJvmThreadContext, current_java_exception_handler) as u32,
            0x10200u32,
        )?;
        let exception = Box::new(JavaClassInstance::from_raw(ptr_exception, &core));
        let result = JavaMethod::handle_exception(&mut core, &jvm, exception).await;
        assert!(matches!(
            result,
            Err(WieError::JavaExceptionUnwind {
                context_base: 0x10218,
                target: 3,
                next_pc: 0x10401
            })
        ));
        let caught: u32 = read_generic(&core, 0x10210)?;
        assert_eq!(caught, ptr_exception);
        write_generic(&mut core, 0x10600, RawJavaMethod::zeroed())?;
        // A method without catches links only its header, with no saved context.
        write_generic(&mut core, 0x1fff4, [0x10600u32, 0, 0x10200])?;
        write_generic(
            &mut core,
            thread_context + offset_of!(KtfJvmThreadContext, current_java_exception_handler) as u32,
            0x1fff4u32,
        )?;
        let exception = Box::new(JavaClassInstance::from_raw(ptr_exception, &core));
        let result = JavaMethod::handle_exception(&mut core, &jvm, exception).await;
        assert!(matches!(result, Err(WieError::JavaException(ptr)) if ptr == ptr_exception));
        write_generic(
            &mut core,
            thread_context + offset_of!(KtfJvmThreadContext, current_java_exception_handler) as u32,
            0x10200u32,
        )?;
        let caught = Box::new(JavaClassInstance::from_raw(caught, &core)) as Box<dyn ClassInstance>;
        let _: () = jvm
            .invoke_virtual(&caught, "java/lang/Throwable", "printStackTrace", "()V", ())
            .await
            .unwrap();

        core.register_svc_handler(6, throw_instance, &jvm)?;
        let throw_instance = core.make_svc_stub(6, 0u32)?;
        core.register_svc_handler(7, throw_from_nested_call, &(jvm.clone(), ptr_exception))?;
        let throwing = core.make_svc_stub(7, 0u32)?;
        let ptr_interface = get_wipi_jb_interface(&mut core)?;
        let interface: WIPIJBInterface = read_generic(&core, ptr_interface)?;
        let mut caller = core.save_context();
        caller.r4 = 0x55;
        core.restore_context(&caller);
        let handler_sp = (caller.sp - size_of::<ArmCoreContext>() as u32) & !7;
        write_generic(&mut core, 0x10218 + 9 * 4, handler_sp)?;
        write_generic(&mut core, 0x10400, [0x4620u16, 0x4770])?; // mov r0, r4; bx lr
        for (entry, args) in [
            (interface.fn_java_jump_1, vec![0, throwing]),
            (interface.fn_java_jump_2, vec![0, 0, throwing]),
            (interface.fn_java_jump_3, vec![0, 0, 0, throwing]),
            (interface.fn_call_native, vec![throwing, 0x10500]),
            (interface.fn_java_jump_2, vec![ptr_exception, 0, throw_instance]),
        ] {
            let result: u32 = core.run_function(entry, &args).await?;
            assert_eq!(result, caller.r4);
        }

        core.map(IMAGE_BASE, 0x1000)?;
        let ptr_context = 0x10280;
        let ptr_frame = 0x10200;
        write_generic(
            &mut core,
            ptr_context,
            MnThreadContext {
                ptr_exception_handler: ptr_frame,
                native_sp: IMAGE_BASE + MN_NATIVE_STACK_SIZE,
                ..MnThreadContext::zeroed()
            },
        )?;
        set_current_mn_thread_context(&mut core, ptr_context)?;
        write_generic(&mut core, SUPPORT_CONTEXT_BASE + offset_of!(KtfJvmSupportContext, is_mn) as u32, 1u32)?;
        write_generic(
            &mut core,
            ptr_frame,
            MnExceptionFrame {
                header: MnExceptionFrameHeader {
                    ptr_method: 0x10000,
                    ..MnExceptionFrameHeader::zeroed()
                },
                current_pc: 1,
                sp: handler_sp,
                return_pc: 0x10401,
                r4: 0x87,
                ..MnExceptionFrame::zeroed()
            },
        )?;
        let exception = Box::new(JavaClassInstance::from_raw(ptr_exception, &core));
        JavaMethod::handle_exception(&mut core, &jvm, exception)
            .await?
            .write(&mut core, 0x10700)?;
        let resumed = core.save_context();
        assert_eq!((resumed.pc & !1, resumed.r0, resumed.r4, resumed.sp), (0x10400, 3, 0x87, handler_sp));
        let frame: MnExceptionFrame = read_generic(&core, ptr_frame)?;
        assert_eq!(frame.ptr_exception, ptr_exception);

        core.restore_context(&caller);
        let ptr_dispatch = IMAGE_BASE;
        let platform: MnPlatform = {
            let ptr_platform = install_mn_platform(&mut core, &jvm, ptr_dispatch)?;
            read_generic(&core, ptr_platform)?
        };
        let ptr_name = 0x10500;
        write_null_terminated_string_bytes(&mut core, ptr_name, b"MNInterface")?;
        let ptr_interface = core.run_function(platform.fn_get_interface, &[ptr_name, u32::MAX, u32::MAX]).await?;
        let interface: MnInterface = read_generic(&core, ptr_interface)?;
        let array_class = jvm.resolve_class("[Ljava/lang/Object;").await.unwrap();
        let ptr_array_class = KtfJvmSupport::class_definition_raw(&*array_class.definition)?;
        for (entry, args) in [
            (interface.fn_new_array, [ptr_array_class, u32::MAX]),
            (interface.fn_new_primitive_array, [0x28, i32::MIN as u32]),
        ] {
            let result: u32 = core.run_function(entry, &args).await?;
            assert_eq!(result, 0x87);
            let frame: MnExceptionFrame = read_generic(&core, ptr_frame)?;
            let caught = JavaClassInstance::from_raw(frame.ptr_exception, &core);
            assert!(jvm.is_instance(&caught, "java/lang/NegativeArraySizeException"));
        }

        done_clone.store(true, Ordering::Relaxed);

        Ok(())
    });

    loop {
        system.tick()?;
        if done.load(Ordering::Relaxed) {
            break;
        }
    }

    Ok(())
}
