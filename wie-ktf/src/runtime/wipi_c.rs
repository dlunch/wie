use alloc::{boxed::Box, vec};

use jvm::Jvm;
use wie_backend::System;
use wie_core_arm::{ArmCore, EmulatedFunction, EmulatedFunctionParam, ResultWriter, SvcId};
use wie_util::{Result, WieError};
use wie_wipi_c::{WIPICMethodBody, WIPICResult};

use crate::runtime::SVC_CATEGORY_WIPIC;
use crate::runtime::svc_ids::{WIPICKernelMethodId, WIPICTableId};

mod context;
pub mod interface;
mod method_table;
mod plugin;
mod user_memory;

use context::KtfWIPICContext;

struct WIPICMethodResult {
    result: WIPICResult,
}

impl ResultWriter<WIPICMethodResult> for WIPICMethodResult {
    fn write(self, core: &mut ArmCore, next_pc: u32) -> Result<()> {
        core.write_return_value(&self.result.results)?;
        core.set_next_pc(next_pc)?;

        Ok(())
    }
}

struct CMethodProxy {
    context: KtfWIPICContext,
    body: WIPICMethodBody,
}

#[async_trait::async_trait]
impl EmulatedFunction<(), WIPICMethodResult, ()> for CMethodProxy {
    async fn call(&self, core: &mut ArmCore, _: &mut ()) -> Result<WIPICMethodResult> {
        let a0 = u32::get(core, 0);
        let a1 = u32::get(core, 1);
        let a2 = u32::get(core, 2);
        let a3 = u32::get(core, 3);
        let a4 = u32::get(core, 4);
        let a5 = u32::get(core, 5);
        let a6 = u32::get(core, 6);
        let a7 = u32::get(core, 7);
        let a8 = u32::get(core, 8);

        let result = self
            .body
            .call(&mut self.context.clone(), vec![a0, a1, a2, a3, a4, a5, a6, a7, a8].into_boxed_slice())
            .await?;

        Ok(WIPICMethodResult { result })
    }
}

async fn handle_wipic_svc(core: &mut ArmCore, (system, jvm): &mut (System, Jvm), id: SvcId) -> Result<()> {
    let _frame = jvm.push_native_frame(&[]);
    let table_id = WIPICTableId::try_from(id.0 >> 16)?;
    let function_id = id.0 as u16;
    let (_, lr) = core.read_pc_lr()?;
    if table_id == WIPICTableId::Kernel && function_id == WIPICKernelMethodId::Reserved1 as u16 {
        return interface::get_wipic_interfaces(core, &mut KtfWIPICContext::new(core.clone(), system.clone(), jvm.clone()))
            .await?
            .write(core, lr);
    }

    let body = method_table::get_method_body(table_id, function_id)
        .ok_or_else(|| WieError::FatalError(alloc::format!("Unknown KTF WIPIC SVC id {:#x}", id.0)))?;

    EmulatedFunction::call(
        &CMethodProxy {
            context: KtfWIPICContext::new(core.clone(), system.clone(), jvm.clone()),
            body,
        },
        core,
        &mut (),
    )
    .await?
    .write(core, lr)
}

pub fn register_wipic_svc_handler(core: &mut ArmCore, system: &System, jvm: &Jvm) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_WIPIC, handle_wipic_svc, &(system.clone(), jvm.clone()))
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc, vec::Vec};
    use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use bytemuck::Zeroable;
    use jvm::{ClassInstance, JavaError};
    use test_utils::TestPlatform;
    use wipi_types::{
        ktf::wipic::{WIPICGraphicsInterface, WIPICInterface},
        wipic::WIPICFramebuffer,
    };

    use wie_backend::{DefaultTaskRunner, Options, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, read_generic, write_generic};

    use crate::runtime::{KtfJvmSupport, KtfJvmThreadContext};

    use super::{SVC_CATEGORY_WIPIC, WIPICKernelMethodId, WIPICTableId, register_wipic_svc_handler};

    #[test]
    fn native_screen_flush_presents_guest_framebuffer() -> Result<()> {
        let paints = Arc::new(AtomicUsize::new(0));
        let observed_paints = paints.clone();
        let platform = TestPlatform::with_paint_handler(move |image| {
            assert_eq!((image.width(), image.height()), (3, 2));
            let expected = [(255, 0, 0), (0, 255, 0)][observed_paints.fetch_add(1, Ordering::Relaxed)];
            let pixel = image.get_pixel(2, 1);
            assert_eq!((pixel.r, pixel.g, pixel.b), expected);
            let neighbor = image.get_pixel(1, 1);
            assert_eq!((neighbor.r, neighbor.g, neighbor.b), (0, 0, 255));
        });
        let system = System::new(Box::new(platform), "", "", DefaultTaskRunner);
        system.platform().screen().resize(3, 2)?;
        let done = Arc::new(AtomicBool::new(false));
        let completed = done.clone();
        let task_system = system.clone();
        system.spawn(async move || {
            let mut core = ArmCore::new(Options::default())?;
            Allocator::init(&mut core)?;
            let mut registers = core.save_context();
            registers.sp = Allocator::alloc(&mut core, 0x100)? + 0x100;
            core.restore_context(&registers);
            let thread = Allocator::alloc(&mut core, size_of::<KtfJvmThreadContext>() as u32)?;
            write_generic(&mut core, thread, KtfJvmThreadContext::zeroed())?;
            KtfJvmSupport::set_current_thread_context(&mut core, thread)?;
            let (jvm, _) = KtfJvmSupport::init(&mut core, &task_system, None, &[]).await?;
            register_wipic_svc_handler(&mut core, &task_system, &jvm)?;
            let get_interfaces = core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICTableId::Kernel.function_id(WIPICKernelMethodId::Reserved1))?;
            let interfaces: u32 = core.run_function(get_interfaces, &[]).await?;
            let interfaces: WIPICInterface = read_generic(&core, interfaces)?;
            let graphics: WIPICGraphicsInterface = read_generic(&core, interfaces.graphics_interface)?;
            let midp: Box<dyn ClassInstance> = jvm
                .get_static_field(
                    "javax/microedition/lcdui/Display",
                    "screenGraphics",
                    "Ljavax/microedition/lcdui/Graphics;",
                )
                .await
                .unwrap();
            let java = jvm
                .new_class("org/kwis/msp/lcdui/Graphics", "(Ljavax/microedition/lcdui/Graphics;)V", (midp,))
                .await
                .unwrap();
            let class = "org/kwis/msp/lcdui/Graphics";
            jvm.invoke_virtual::<_, ()>(&java, class, "setColor", "(I)V", (0x0302fa,)).await.unwrap();
            jvm.invoke_virtual::<_, ()>(&java, class, "fillRect", "(IIII)V", (1, 1, 1, 1))
                .await
                .unwrap();
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&java, class, "getPixel", "(II)I", (1, 1)).await.unwrap(),
                0x0302fa
            );
            let handle: u32 = core.run_function(graphics.get_screen_framebuffer, &[0]).await?;
            let framebuffer_data: u32 = read_generic(&core, handle)?;
            let framebuffer: WIPICFramebuffer = read_generic(&core, framebuffer_data + 8)?;
            let pixels: u32 = read_generic(&core, framebuffer.buf.0)?;
            let flush: u32 = read_generic(&core, interfaces.interface_12 + 4)?;
            jvm.collect_garbage().unwrap();
            assert_eq!(framebuffer.bpp, u16::BITS);
            assert_eq!(read_generic::<u16, _>(&core, pixels + 8 + framebuffer.bpl + 2)?, 0x001f);
            let address = pixels + 8 + framebuffer.bpl + 2 * size_of::<u16>() as u32;
            write_generic(&mut core, address, 0xf800u16)?;
            jvm.invoke_virtual::<_, ()>(&java, class, "translate", "(II)V", (1, 0)).await.unwrap();
            jvm.invoke_virtual::<_, ()>(&java, class, "setClip", "(IIII)V", (1, 1, 1, 1))
                .await
                .unwrap();
            let bytes = jvm.instantiate_array("B", 12).await.unwrap();
            jvm.invoke_virtual::<_, ()>(&java, class, "getPixels", "(IIII[BII)V", (0, 0, 2, 2, bytes.clone(), 1, 6))
                .await
                .unwrap();
            let read: Vec<i8> = jvm.load_array(&bytes, 0, 12).await.unwrap();
            assert_eq!(read, [0, -1, -1, -1, -1, 0, 0, 31, 0, 0, -8, 0]);
            for (x, offset, expected) in [
                (1, 1, "java/lang/IllegalArgumentException"),
                (0, 3, "java/lang/ArrayIndexOutOfBoundsException"),
            ] {
                let result = jvm
                    .invoke_virtual::<_, ()>(&java, class, "getPixels", "(IIII[BII)V", (x, 0, 2, 2, bytes.clone(), offset, 6))
                    .await;
                let Err(JavaError::JavaException(exception)) = result else {
                    panic!("expected {expected}")
                };
                assert_eq!(exception.class_definition().name(), expected);
            }
            core.run_function::<u32>(flush, &[]).await?;
            jvm.invoke_virtual::<_, ()>(&java, class, "setColor", "(I)V", (0x00ff00,)).await.unwrap();
            jvm.invoke_virtual::<_, ()>(&java, class, "fillRect", "(IIII)V", (1, 1, 1, 1))
                .await
                .unwrap();
            assert_eq!(read_generic::<u16, _>(&core, address)?, 0x07e0);
            assert_eq!(core.run_function::<u32>(graphics.get_screen_framebuffer, &[0]).await?, handle);
            core.run_function::<u32>(flush, &[]).await?;
            completed.store(true, Ordering::Relaxed);
            Ok(())
        });
        while !done.load(Ordering::Relaxed) {
            system.tick()?;
        }
        assert_eq!(paints.load(Ordering::Relaxed), 2);
        Ok(())
    }
}
