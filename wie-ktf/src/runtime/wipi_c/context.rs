use alloc::{boxed::Box, string::String, sync::Arc, vec, vec::Vec};

use jvm::{ClassInstance, Jvm, runtime::JavaLangString};
use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr, WIPICWord};

use wie_backend::{AsyncCallable, Event, Instant, System, canvas::Rgb565Pixel};
use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::JvmSupport;
use wie_midp::classes::javax::microedition::lcdui::Display;
use wie_util::{ByteRead, ByteWrite, Result, WieError, read_generic, write_generic};
use wie_wipi_c::{WIPICAllocation, WIPICContext, WIPICMethodBody, api::graphics::PixelOrder};

use crate::runtime::{KtfJvmSupport, with_arm_context};

// All indirect allocations keep their data this far past the block pointer stored in the handle.
const INDIRECT_DATA_OFFSET: WIPICWord = 8;

#[derive(Clone)]
pub struct KtfWIPICContext {
    core: ArmCore,
    system: System,
    jvm: Jvm, // We need jvm to access resource in jvm. TODO is there better way to do this?
}

impl KtfWIPICContext {
    pub fn new(core: ArmCore, system: System, jvm: Jvm) -> Self {
        Self { core, system, jvm }
    }
}

#[async_trait::async_trait]
impl WIPICContext for KtfWIPICContext {
    async fn screen_framebuffer(&mut self) -> Result<Option<WIPICFramebuffer>> {
        let screen = match Display::screen_buffer::<Rgb565Pixel>(&self.jvm).await {
            Ok(screen) => screen,
            Err(error) => return Err(JvmSupport::to_wie_err(&self.jvm, error).await),
        };
        // Guest code reads pixels through this handle, so its block pointer must land on the Java array's elements.
        let buf = self.alloc_raw(size_of::<WIPICWord>() as WIPICWord)?;
        let elements = KtfJvmSupport::array_elements_raw(&screen.pixels)?;
        write_generic(&mut self.core, buf, elements - INDIRECT_DATA_OFFSET)?;
        Ok(Some(WIPICFramebuffer {
            width: screen.width as u32,
            height: screen.height as u32,
            bpl: screen.stride as u32,
            bpp: u16::BITS,
            buf: WIPICIndirectPtr(buf),
        }))
    }

    fn alloc_raw(&mut self, size: WIPICWord) -> Result<WIPICWord> {
        Allocator::alloc(&mut self.core, size)
    }

    fn alloc(&mut self, size: WIPICWord) -> Result<WIPICIndirectPtr> {
        let ptr = Allocator::alloc(&mut self.core, size + 12)?; // all allocation has indirect pointer
        write_generic(&mut self.core, ptr, ptr + 4)?;
        write_generic(&mut self.core, ptr + 4, size)?;
        self.core.write_bytes(ptr + 12, &vec![0; size as usize])?;

        Ok(WIPICIndirectPtr(ptr))
    }

    fn read_allocation(&self, memory: WIPICIndirectPtr) -> Result<Option<WIPICAllocation>> {
        let [base, size]: [WIPICWord; 2] = read_generic(&self.core, memory.0)?;
        if base != memory.0 + 4 || !Allocator::is_allocated(&self.core, memory.0, size + 12)? {
            return Ok(None);
        }

        Ok(Some(WIPICAllocation {
            address: memory.0,
            size: size + 12,
        }))
    }

    fn free_raw(&mut self, address: WIPICWord, size: WIPICWord) -> Result<()> {
        Allocator::free(&mut self.core, address, size)?;

        Ok(())
    }

    fn data_ptr(&self, memory: WIPICIndirectPtr) -> Result<WIPICWord> {
        let base: WIPICWord = read_generic(&self.core, memory.0)?;

        Ok(base + INDIRECT_DATA_OFFSET)
    }

    fn system(&self) -> &System {
        &self.system
    }

    async fn call_function(&mut self, address: WIPICWord, args: &[WIPICWord]) -> Result<WIPICWord> {
        self.core
            .run_function(address, args)
            .await
            .map_err(|error| with_arm_context(&self.core, error))
    }

    fn spawn(&mut self, callback: WIPICMethodBody) -> Result<()> {
        struct SpawnProxy {
            context: KtfWIPICContext,
            callback: WIPICMethodBody,
        }

        impl AsyncCallable<Result<()>> for SpawnProxy {
            async fn call(mut self) -> Result<()> {
                self.context.jvm.attach_thread(None).await.unwrap();
                self.callback.call(&mut self.context, &[]).await?;
                self.context.jvm.detach_thread().unwrap();

                Ok(())
            }
        }

        self.system.spawn(SpawnProxy {
            context: self.clone(),
            callback,
        });

        Ok(())
    }

    async fn java_property(&self, name: &str) -> Result<Option<String>> {
        let name = JavaLangString::from_rust_string(&self.jvm, name).await.unwrap();
        let value: Option<Arc<dyn ClassInstance>> = self
            .jvm
            .invoke_static("java/lang/System", "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", (name,))
            .await
            .unwrap();

        Ok(match value {
            Some(value) => Some(JavaLangString::to_rust_string(&self.jvm, &value).await.unwrap()),
            None => None,
        })
    }

    async fn get_resource_size(&self, name: &str) -> Result<Option<usize>> {
        JvmSupport::resource_size(&self.jvm, name).await
    }

    async fn read_resource(&self, name: &str) -> Result<Vec<u8>> {
        JvmSupport::read_resource(&self.jvm, name)
            .await?
            .ok_or_else(|| WieError::FatalError(alloc::format!("Resource disappeared before read: {name:?}")))
    }

    fn set_timer(&mut self, due: Instant, callback: WIPICMethodBody) {
        let context = self.clone();

        self.system().event_queue().push(Event::timer(due, move || {
            let mut context = context.clone();

            async move {
                callback.call(&mut context, &[]).await?;
                Ok(())
            }
        }))
    }

    fn pixel_operation_order(&self) -> PixelOrder {
        PixelOrder::SourceFirst
    }
}

impl ByteRead for KtfWIPICContext {
    fn read_bytes(&self, address: WIPICWord, result: &mut [u8]) -> wie_util::Result<usize> {
        self.core.read_bytes(address, result)
    }
}

impl ByteWrite for KtfWIPICContext {
    fn write_bytes(&mut self, address: WIPICWord, data: &[u8]) -> wie_util::Result<()> {
        self.core.write_bytes(address, data)
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, format, string::ToString, sync::Arc};
    use core::sync::atomic::{AtomicBool, Ordering};

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::{DefaultTaskRunner, Options, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_jvm_support::JvmSupport;
    use wie_util::{ByteRead, ByteWrite, Result, read_generic, write_generic};
    use wie_wipi_c::{
        WIPICContext,
        api::{graphics, kernel},
    };

    use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr};

    use super::KtfWIPICContext;
    use crate::runtime::{
        KtfJvmSupport,
        java::self_relocating::thread_context::{allocate_thread_context, set_current_thread_context},
    };

    #[test]
    fn kernel_allocators_return_null_when_requests_cannot_be_satisfied() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut context = KtfWIPICContext::new(core, system, jvm);

            for size in [i32::MAX as u32, u32::MAX] {
                assert_eq!(kernel::alloc(&mut context, size).await.unwrap().0, 0);
                assert_eq!(kernel::calloc(&mut context, size).await.unwrap().0, 0);
            }
            Ok(())
        })
    }

    #[test]
    fn destroying_offscreen_framebuffers_releases_their_pixels() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut context = KtfWIPICContext::new(core, system, jvm);

            let handle = graphics::create_offscreen_framebuffer(&mut context, 8, 8).await.unwrap();
            let framebuffer: WIPICFramebuffer = read_generic(&context, context.data_ptr(handle).unwrap()).unwrap();
            graphics::destroy_offscreen_framebuffer(&mut context, handle).await.unwrap();

            let replacement = graphics::create_offscreen_framebuffer(&mut context, 8, 8).await.unwrap();
            let replacement_framebuffer: WIPICFramebuffer = read_generic(&context, context.data_ptr(replacement).unwrap()).unwrap();
            assert_eq!(replacement.0, handle.0);
            assert_eq!(replacement_framebuffer.buf.0, framebuffer.buf.0);
            Ok(())
        })
    }

    #[test]
    fn creating_an_image_releases_a_buffer_that_holds_only_that_image() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut context = KtfWIPICContext::new(core, system, jvm);

            let framebuffer = graphics::create_offscreen_framebuffer(&mut context, 8, 8).await.unwrap();
            let output = context.alloc_raw(4).unwrap();
            let encoded = WIPICIndirectPtr(graphics::encode_image(&mut context, framebuffer, 0, 0, 8, 8, output).await.unwrap());
            let len: u32 = read_generic(&context, output).unwrap();
            let mut image = alloc::vec![0; len as usize];
            context.read_bytes(context.data_ptr(encoded).unwrap(), &mut image).unwrap();

            graphics::create_image(&mut context, output, encoded, 0, len).await.unwrap();
            assert_eq!(kernel::alloc(&mut context, len).await.unwrap().0, encoded.0);

            // Two images in one buffer.
            let pack = kernel::alloc(&mut context, len * 2).await.unwrap();
            for offset in [0, len] {
                context.write_bytes(context.data_ptr(pack).unwrap() + offset, &image).unwrap();
            }
            for offset in [0, len] {
                graphics::create_image(&mut context, output, pack, offset, len).await.unwrap();
                assert!(context.live_allocation(pack).unwrap().is_some());
            }

            // A handle the app laid out inside its own allocation.
            let pool = kernel::alloc(&mut context, len * 2).await.unwrap();
            let inner = WIPICIndirectPtr(context.data_ptr(pool).unwrap());
            write_generic(&mut context, inner.0, [inner.0 + 4, len]).unwrap();
            context.write_bytes(context.data_ptr(inner).unwrap(), &image).unwrap();
            graphics::create_image(&mut context, output, inner, 0, len).await.unwrap();
            assert!(context.live_allocation(pool).unwrap().is_some());
            Ok(())
        })
    }

    #[test]
    fn indirect_allocations_clear_reused_payloads() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut context = KtfWIPICContext::new(core, system, jvm);

            for size in [84, 1024] {
                let memory = kernel::alloc(&mut context, size).await.unwrap();
                let address = context.data_ptr(memory).unwrap();
                context.write_bytes(address, &alloc::vec![0xa5; size as usize]).unwrap();
                kernel::free(&mut context, memory).await.unwrap();

                let reused = kernel::alloc(&mut context, size).await.unwrap();
                let mut bytes = alloc::vec![0xff; size as usize];
                context.read_bytes(context.data_ptr(reused).unwrap(), &mut bytes).unwrap();
                assert!(bytes.iter().all(|byte| *byte == 0));
                kernel::free(&mut context, reused).await.unwrap();
            }
            Ok(())
        })
    }

    #[test]
    fn free_ignores_handles_that_are_not_live() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut context = KtfWIPICContext::new(core, system, jvm);

            // A handle freed twice, after its block went to another allocation, leaves that
            // allocation alone; so do pointers that were never handles, mapped or not.
            let memory = kernel::alloc(&mut context, 84).await.unwrap();
            kernel::free(&mut context, memory).await.unwrap();
            let raw = context.alloc_raw(96).unwrap();
            assert_eq!(raw, memory.0);
            context.write_bytes(raw, &[0x41, 0, 0x42, 0, 0x43, 0, 0x44, 0]).unwrap();
            kernel::free(&mut context, memory).await.unwrap();
            assert!(Allocator::is_allocated(&context.core, raw, 96).unwrap());
            kernel::free(&mut context, WIPICIndirectPtr(raw + 16)).await.unwrap();
            kernel::free(&mut context, WIPICIndirectPtr(0x10)).await.unwrap();
            assert!(Allocator::is_allocated(&context.core, raw, 96).unwrap());
            Ok(())
        })
    }

    #[test]
    fn timer_fault_diagnostics_survive_java_exception_restoration() -> Result<()> {
        let system = System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner);
        let done = Arc::new(AtomicBool::new(false));
        let done_task = done.clone();
        let system_task = system.clone();

        system.spawn(async move || {
            let mut core = ArmCore::new(wie_backend::Options::default())?;
            Allocator::init(&mut core)?;
            let mut caller = core.save_context();
            caller.sp = Allocator::alloc(&mut core, 0x100)? + 0x100;
            caller.cpsr = 0x10;
            core.restore_context(&caller);
            let (thread, _) = allocate_thread_context(&mut core)?;
            set_current_thread_context(&mut core, thread)?;
            let (jvm, _) = KtfJvmSupport::init(&mut core, &system_task, None, &[]).await?;
            let queue = jvm.new_class("net/wie/EventQueue", "()V", ()).await.unwrap();
            let timer = Allocator::alloc(&mut core, size_of::<kernel::WIPICTimer>() as u32)?;
            let mut context = KtfWIPICContext::new(core.clone(), system_task.clone(), jvm.clone());

            for instruction in [0x6800u16, 0xe800] {
                let callback = Allocator::alloc(&mut core, 6)?;
                write_generic(&mut core, callback, 0x2455u16)?; // movs r4, #0x55
                write_generic(&mut core, callback + 2, 0x2000u16)?; // movs r0, #0
                write_generic(&mut core, callback + 4, instruction)?; // ldr r0, [r0] or undefined instruction
                kernel::def_timer(&mut context, timer, callback + 1).await?;
                assert!(matches!(kernel::set_timer(&mut context, timer, 0, 0, 0).await, Ok(0)));
                let event = jvm.instantiate_array("I", 4).await.unwrap();
                let error = jvm
                    .invoke_virtual::<_, ()>(&queue, "net/wie/EventQueue", "getNextEvent", "([I)V", (event,))
                    .await
                    .unwrap_err();
                let message = JvmSupport::to_wie_err(&jvm, error).await.to_string();
                let expected = if instruction == 0xe800 {
                    format!("Undefined instruction at {:#x}", callback + 4)
                } else {
                    "Invalid memory access; address: 0".into()
                };
                assert!(message.contains(&expected), "Expected {expected}: {message}");
                assert!(message.contains("R4: 0x55"), "{message}");
                assert_eq!(message.matches("Possible call stack:").count(), 1, "{message}");
                let restored = core.save_context();
                assert_eq!(
                    (restored.r4, restored.sp, restored.lr, restored.pc),
                    (caller.r4, caller.sp, caller.lr, caller.pc)
                );
            }
            done_task.store(true, Ordering::Relaxed);
            Ok(())
        });
        while !done.load(Ordering::Relaxed) {
            system.tick()?;
        }
        Ok(())
    }
}
