mod context;
pub mod interface;
mod svc_ids;

use alloc::format;
use bytemuck::Contiguous;
use jvm::Jvm;
use wie_backend::System;
use wie_core_arm::{ArmCore, EmulatedFunction, ResultWriter, SvcId, stdlib};
use wie_util::{Result, WieError, read_generic, read_null_terminated_string_bytes, sprintf, write_generic, write_null_terminated_string_bytes};
use wie_wipi_c::{
    MethodImpl, WIPICContext, WIPICMethodResult,
    api::{fs, graphics, kernel, media, misc},
};
use wipi_types::wipic::{WIPICError, WIPICFramebuffer};

use context::{CLONE_FRAMEBUFFER_PTR, SktWIPICContext};
use svc_ids::WIPICSvcId;

const SVC_CATEGORY_WIPIC: u32 = 1;

async fn handle_wipic_svc(core: &mut ArmCore, (system, jvm): &mut (System, Jvm), id: SvcId) -> Result<()> {
    let _frame = jvm.push_native_frame(&[]);
    let method = WIPICSvcId::from_integer(id.0).ok_or_else(|| WieError::Unimplemented(format!("Unknown SKT WIPI-C method {}", id.0)))?;
    let (_, lr) = core.read_pc_lr()?;
    let (count, body) = match method {
        WIPICSvcId::Printk | WIPICSvcId::Sprintk => {
            // A variadic call can reach the guest stack after R0–R3. Read only arguments requested by the format.
            let format_index = usize::from(matches!(method, WIPICSvcId::Sprintk));
            let ptr_format = core.read_param(format_index)?;
            let destination = if matches!(method, WIPICSvcId::Sprintk) {
                let dest = core.read_param(0)?;
                tracing::debug!("MC_knlSprintk({dest:#x}, {ptr_format:#x}, ...)");
                Some(dest)
            } else {
                tracing::debug!("MC_knlPrintk({ptr_format:#x}, ...)");
                None
            };
            let format = read_null_terminated_string_bytes(core, ptr_format)?;
            let output = sprintf(core, &format, (format_index + 1..).map(|index| core.read_param(index)))?;
            if let Some(dest) = destination {
                write_null_terminated_string_bytes(core, dest, &output)?;
            } else {
                system.platform().write_stdout(encoding_rs::EUC_KR.decode(&output).0.as_bytes());
            }
            return (output.len() as u32).write(core, lr);
        }

        WIPICSvcId::Exit => (1, kernel::exit.into_body()),
        WIPICSvcId::GetCurProgramId => (0, kernel::get_cur_program_id.into_body()),
        WIPICSvcId::CreateSharedBuf => (2, kernel::create_shared_buf.into_body()),
        WIPICSvcId::DestroySharedBuf => (1, kernel::destroy_shared_buf.into_body()),
        WIPICSvcId::GetSharedBuf => (1, kernel::get_shared_buf.into_body()),
        WIPICSvcId::Alloc => (1, kernel::alloc.into_body()),
        WIPICSvcId::Calloc => (1, kernel::calloc.into_body()),
        WIPICSvcId::Free => (1, kernel::free.into_body()),
        WIPICSvcId::GetTotalMemory => (0, kernel::get_total_memory.into_body()),
        WIPICSvcId::GetFreeMemory => (0, kernel::get_free_memory.into_body()),
        WIPICSvcId::DefTimer => (2, kernel::def_timer.into_body()),
        WIPICSvcId::SetTimer => (4, kernel::set_timer.into_body()),
        WIPICSvcId::UnsetTimer => (1, kernel::unset_timer.into_body()),
        WIPICSvcId::CurrentTime => (0, kernel::current_time.into_body()),
        WIPICSvcId::GetSystemProperty => (3, kernel::get_system_property.into_body()),
        WIPICSvcId::GetResourceId => (2, kernel::get_resource_id.into_body()),
        WIPICSvcId::GetResource => (3, kernel::get_resource.into_body()),
        WIPICSvcId::Reserved5 => (2, reserved5.into_body()),
        WIPICSvcId::GetPlatformVersion => (2, kernel::get_platform_version.into_body()),
        WIPICSvcId::GetImageProperty => (2, graphics::get_image_property.into_body()),
        WIPICSvcId::GetImageFramebuffer => (1, graphics::get_image_framebuffer.into_body()),
        WIPICSvcId::GetScreenFramebuffer => (1, graphics::get_screen_framebuffer.into_body()),
        WIPICSvcId::DestroyOffscreenFramebuffer => (1, graphics::destroy_offscreen_framebuffer.into_body()),
        WIPICSvcId::CreateOffscreenFramebuffer => (2, graphics::create_offscreen_framebuffer.into_body()),
        WIPICSvcId::InitContext => (1, graphics::init_context.into_body()),
        WIPICSvcId::SetContext => (3, graphics::set_context.into_body()),
        WIPICSvcId::GetContext => (3, graphics::get_context.into_body()),
        WIPICSvcId::PutPixel => (4, graphics::put_pixel.into_body()),
        WIPICSvcId::DrawLine => (6, graphics::draw_line.into_body()),
        WIPICSvcId::DrawRect => (6, graphics::draw_rect.into_body()),
        WIPICSvcId::FillRect => (6, graphics::fill_rect.into_body()),
        WIPICSvcId::CopyFrameBuffer => (9, graphics::copy_frame_buffer.into_body()),
        WIPICSvcId::DrawImage => (9, graphics::draw_image.into_body()),
        WIPICSvcId::CopyArea => (8, graphics::copy_area.into_body()),
        WIPICSvcId::DrawString => (6, graphics::draw_string.into_body()),
        WIPICSvcId::FlushLcd => (6, graphics::flush_lcd.into_body()),
        WIPICSvcId::GetPixelFromRgb => (3, graphics::get_pixel_from_rgb.into_body()),
        WIPICSvcId::GetRgbFromPixel => (4, graphics::get_rgb_from_pixel.into_body()),
        WIPICSvcId::GetDisplayInfo => (2, graphics::get_display_info.into_body()),
        WIPICSvcId::Repaint => (5, graphics::repaint.into_body()),
        WIPICSvcId::GetFont => (3, graphics::get_font.into_body()),
        WIPICSvcId::GetFontHeight => (1, graphics::get_font_height.into_body()),
        WIPICSvcId::GetFontAscent => (1, graphics::get_font_ascent.into_body()),
        WIPICSvcId::GetFontDescent => (1, graphics::get_font_descent.into_body()),
        WIPICSvcId::GetStringWidth => (3, graphics::get_string_width.into_body()),
        WIPICSvcId::CreateImage => (4, graphics::create_image.into_body()),
        WIPICSvcId::DestroyImage => (1, graphics::destroy_image.into_body()),
        WIPICSvcId::PostEvent => (4, graphics::post_event.into_body()),
        WIPICSvcId::SetCloneScreenFramebuffer => (2, set_clone_screen_framebuffer.into_body()),
        WIPICSvcId::FsOpen => (3, fs::open.into_body()),
        WIPICSvcId::FsRead => (3, fs::read.into_body()),
        WIPICSvcId::FsWrite => (3, fs::write.into_body()),
        WIPICSvcId::FsClose => (1, fs::close.into_body()),
        WIPICSvcId::FsSeek => (3, fs::seek.into_body()),
        WIPICSvcId::FsRemove => (2, fs::remove.into_body()),
        WIPICSvcId::FsExists => (2, fs::exists.into_body()),
        WIPICSvcId::FsTell => (1, fs::tell.into_body()),
        WIPICSvcId::BackLight => (4, misc::back_light.into_body()),
        WIPICSvcId::ClipCreate => (3, media::clip_create.into_body()),
        WIPICSvcId::ClipFree => (1, media::clip_free.into_body()),
        WIPICSvcId::ClipGetType => (3, media::clip_get_type.into_body()),
        WIPICSvcId::ClipPutData => (3, media::clip_put_data.into_body()),
        WIPICSvcId::ClipGetData => (3, media::clip_get_data.into_body()),
        WIPICSvcId::ClipClearData => (1, media::clip_clear_data.into_body()),
        WIPICSvcId::ClipSetPosition => (2, media::clip_set_position.into_body()),
        WIPICSvcId::ClipGetVolume => (1, media::clip_get_volume.into_body()),
        WIPICSvcId::ClipSetVolume => (2, media::clip_set_volume.into_body()),
        WIPICSvcId::Play => (2, media::play.into_body()),
        WIPICSvcId::Pause => (1, media::pause.into_body()),
        WIPICSvcId::Resume => (1, media::resume.into_body()),
        WIPICSvcId::Stop => (1, media::stop.into_body()),
        WIPICSvcId::Record => (1, media::record.into_body()),
        WIPICSvcId::GetVolume => (0, media::get_volume.into_body()),
        WIPICSvcId::SetVolume => (1, media::set_volume.into_body()),
        WIPICSvcId::Vibrator => (2, media::vibrator.into_body()),
        WIPICSvcId::SetMuteState => (2, media::set_mute_state.into_body()),
        WIPICSvcId::GetMuteState => (1, media::get_mute_state.into_body()),
        WIPICSvcId::ClipGetInfo => (4, media::clip_get_info.into_body()),
        WIPICSvcId::Strcpy => return EmulatedFunction::call(&stdlib::strcpy, core, &mut ()).await?.write(core, lr),
        WIPICSvcId::Strncpy => return EmulatedFunction::call(&stdlib::strncpy, core, &mut ()).await?.write(core, lr),
        WIPICSvcId::Strcat => return EmulatedFunction::call(&stdlib::strcat, core, &mut ()).await?.write(core, lr),
        WIPICSvcId::Strcmp => return EmulatedFunction::call(&stdlib::strcmp, core, &mut ()).await?.write(core, lr),
        WIPICSvcId::Strstr => return EmulatedFunction::call(&stdlib::strstr, core, &mut ()).await?.write(core, lr),
        WIPICSvcId::Strlen => return EmulatedFunction::call(&stdlib::strlen, core, &mut ()).await?.write(core, lr),
        WIPICSvcId::Memcpy => return EmulatedFunction::call(&stdlib::memcpy, core, &mut ()).await?.write(core, lr),
        WIPICSvcId::Memmove => return EmulatedFunction::call(&stdlib::memmove, core, &mut ()).await?.write(core, lr),
        WIPICSvcId::Memset => return EmulatedFunction::call(&stdlib::memset, core, &mut ()).await?.write(core, lr),
    };
    let mut args = [0; 9];
    for (index, arg) in args[..count].iter_mut().enumerate() {
        *arg = core.read_param(index)?;
    }
    let mut context = SktWIPICContext {
        core: core.clone(),
        system: system.clone(),
        jvm: jvm.clone(),
    };
    let result = body.call(&mut context, &args[..count]).await?;
    core.write_return_value(&result.results)?;
    core.set_next_pc(lr)
}

// ApiLink.h reserves this slot. The observed caller passes an orientation string and zero, then discards R0.
async fn reserved5(_context: &mut dyn WIPICContext, command: u32, argument: u32) -> Result<i32> {
    tracing::warn!("stub MC_knlReserved5({command:#x}, {argument:#x})");
    Ok(0)
}

async fn set_clone_screen_framebuffer(context: &mut dyn WIPICContext, screen: u32, ptr_framebuffer: u32) -> WIPICMethodResult<i32> {
    tracing::debug!("OEMC_grpSetCloneScreenFrameBuffer({screen}, {ptr_framebuffer:#x})");
    if screen != 0 || ptr_framebuffer == 0 {
        return Err(WIPICError::Invalid.into());
    }
    let mut clone_framebuffer = read_generic::<u32, _>(context, CLONE_FRAMEBUFFER_PTR)?;
    if clone_framebuffer == 0 {
        let source = graphics::get_screen_framebuffer(context, screen).await?;
        let record: WIPICFramebuffer = read_generic(context, context.data_ptr(source)?)?;
        let image = graphics::FrameBuffer(record).image(context)?;
        let result = graphics::FrameBuffer::from_image(context, &*image).and_then(|framebuffer| framebuffer.into_handle(context));
        clone_framebuffer = match result {
            Ok(handle) => handle.0,
            Err(WieError::AllocationFailure) => return Err(WIPICError::NoMemory.into()),
            Err(error) => return Err(error.into()),
        };
        write_generic(context, CLONE_FRAMEBUFFER_PTR, clone_framebuffer)?;
    }
    write_generic(context, ptr_framebuffer, clone_framebuffer)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use crate::native::SktTaskRunner;
    use alloc::boxed::Box;
    use core::mem::offset_of;
    use wie_core_arm::Allocator;
    use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation};
    use wie_util::ByteWrite;
    use wipi_types::skt::wipic::{ApiLinkTable, KnlApiLinkTable};

    use test_utils::TestPlatform;
    use wie_backend::{NextTick, Options};

    use super::*;

    #[test]
    fn platform_version_checks_the_callers_buffer() -> Result<()> {
        let mut core = ArmCore::new(Options::default())?;
        let system = System::new(Box::new(TestPlatform::new()), "", "", SktTaskRunner { core: core.clone() });
        Allocator::init(&mut core)?;
        let root = Allocator::alloc(&mut core, size_of::<ApiLinkTable>() as u32)?;
        let output = Allocator::alloc(&mut core, 7)?;
        core.write_bytes(output, &[0xff; 7])?;

        let mut core_clone = core.clone();
        let system_clone = system.clone();
        system.spawn(async move || {
            let jvm = JvmSupport::new_jvm(&system_clone, None, Box::new([]), &[], RustJavaJvmImplementation).await?;
            interface::install_wipic_interfaces(&mut core_clone, &system_clone, &jvm, root)?;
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
