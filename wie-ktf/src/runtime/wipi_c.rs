use jvm::Jvm;
use wie_backend::System;
use wie_core_arm::{ArmCore, ResultWriter, SvcId};
use wie_util::{Result, WieError};

use crate::runtime::SVC_CATEGORY_WIPIC;
use crate::runtime::svc_ids::{WIPICKernelMethodId, WIPICTableId};

mod context;
pub mod interface;
mod method_table;
pub mod mn;
mod plugin;
mod user_memory;

use context::KtfWIPICContext;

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

    if table_id == WIPICTableId::Mn {
        mn::restore_thunk_arguments(core, function_id)?;
    }

    let body = method_table::get_method_body(table_id, function_id)
        .ok_or_else(|| WieError::FatalError(alloc::format!("Unknown KTF WIPIC SVC id {:#x}", id.0)))?;

    let mut args = [0; 9];
    for (index, arg) in args.iter_mut().enumerate() {
        *arg = core.read_param(index)?;
    }
    let mut context = KtfWIPICContext::new(core.clone(), system.clone(), jvm.clone());
    let result = body.call(&mut context, &args).await?;
    core.write_return_value(&result.results)?;
    core.set_next_pc(lr)
}

pub fn register_wipic_svc_handler(core: &mut ArmCore, system: &System, jvm: &Jvm) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_WIPIC, handle_wipic_svc, &(system.clone(), jvm.clone()))
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc};
    use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use jvm::ClassInstance;
    use test_utils::TestPlatform;
    use wipi_types::{
        ktf::wipic::WIPICInterface,
        wipic::{WIPICFramebuffer, WIPICGraphicsInterface},
    };

    use wie_backend::{DefaultTaskRunner, Options, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, read_generic, write_generic};

    use crate::runtime::{
        KtfJvmSupport,
        java::self_relocating::thread_context::{allocate_thread_context, set_current_thread_context},
    };

    use super::{SVC_CATEGORY_WIPIC, WIPICKernelMethodId, WIPICTableId, register_wipic_svc_handler};

    #[test]
    fn java_and_native_draws_share_the_presented_screen_framebuffer() -> Result<()> {
        let paints = Arc::new(AtomicUsize::new(0));
        let observed_paints = paints.clone();
        let platform = TestPlatform::with_paint_handler(move |image| {
            assert_eq!((image.width(), image.height()), (3, 2));
            let expected = [(255, 0, 0), (0, 255, 0), (255, 255, 0)][observed_paints.fetch_add(1, Ordering::Relaxed)];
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
            let (thread, _) = allocate_thread_context(&mut core)?;
            set_current_thread_context(&mut core, thread)?;
            let (jvm, _) = KtfJvmSupport::init(&mut core, &task_system, None, &[]).await?;
            register_wipic_svc_handler(&mut core, &task_system, &jvm)?;
            let get_interfaces = core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICTableId::Kernel.function_id(WIPICKernelMethodId::Reserved1))?;
            let interfaces: u32 = core.run_function(get_interfaces, &[]).await?;
            let interfaces: WIPICInterface = read_generic(&core, interfaces)?;
            let graphics: WIPICGraphicsInterface = read_generic(&core, interfaces.graphics_interface)?;
            let midp: Arc<dyn ClassInstance> = jvm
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
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&java, class, "getPixel", "(II)I", (1, 1)).await.unwrap(),
                0xff0000
            );
            core.run_function::<u32>(flush, &[]).await?;
            jvm.invoke_virtual::<_, ()>(&java, class, "setColor", "(I)V", (0x00ff00,)).await.unwrap();
            jvm.invoke_virtual::<_, ()>(&java, class, "fillRect", "(IIII)V", (1, 1, 1, 1))
                .await
                .unwrap();
            assert_eq!(read_generic::<u16, _>(&core, address)?, 0x07e0);
            core.run_function::<u32>(flush, &[]).await?;
            let offscreen: u32 = core.run_function(graphics.create_offscreen_framebuffer, &[3, 2]).await?;
            let offscreen_data: u32 = read_generic(&core, offscreen)?;
            let offscreen_framebuffer: WIPICFramebuffer = read_generic(&core, offscreen_data + 8)?;
            let offscreen_pixels: u32 = read_generic(&core, offscreen_framebuffer.buf.0)?;
            write_generic(
                &mut core,
                offscreen_pixels + 8 + offscreen_framebuffer.bpl + 2 * size_of::<u16>() as u32,
                0xffe0u16,
            )?;
            // Only the flushed region reaches the screen framebuffer, so the blue neighbor stays.
            core.run_function::<()>(graphics.flush_lcd, &[0, offscreen, 2, 1, 1, 1]).await?;
            assert_eq!(read_generic::<u16, _>(&core, address)?, 0xffe0);
            completed.store(true, Ordering::Relaxed);
            Ok(())
        });
        while !done.load(Ordering::Relaxed) {
            system.tick()?;
        }
        assert_eq!(paints.load(Ordering::Relaxed), 3);
        Ok(())
    }
}
