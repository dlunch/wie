use alloc::{boxed::Box, format, vec, vec::Vec};

use jvm::Jvm;
use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr, WIPICWord};

use wie_backend::{System, canvas::Rgb565Pixel};
use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::JvmSupport;
use wie_midp::classes::javax::microedition::lcdui::Display;
use wie_util::{ByteWrite, Result, WieError, read_generic, write_generic};
use wie_wipi_c::{WIPICAllocation, api::graphics::PixelOrder};
use wie_wipi_c_runtime::{ArmWIPICContext, WIPICCarrier};

use crate::runtime::KtfJvmSupport;

// All indirect allocations keep their data this far past the block pointer stored in the handle.
const INDIRECT_DATA_OFFSET: WIPICWord = 8;

pub type KtfWIPICContext = ArmWIPICContext<KtfWIPICCarrier>;

#[derive(Clone)]
pub struct KtfWIPICCarrier;

#[async_trait::async_trait]
impl WIPICCarrier for KtfWIPICCarrier {
    const PIXEL_OPERATION_ORDER: PixelOrder = PixelOrder::SourceFirst;

    async fn screen_framebuffer(core: &mut ArmCore, jvm: &Jvm) -> Result<Option<WIPICFramebuffer>> {
        let screen = match Display::screen_buffer::<Rgb565Pixel>(jvm).await {
            Ok(screen) => screen,
            Err(error) => return Err(JvmSupport::to_wie_err(jvm, error).await),
        };
        // Guest code reads pixels through this handle, so its block pointer must land on the Java array's elements.
        let buf = Allocator::alloc(core, size_of::<WIPICWord>() as WIPICWord)?;
        let elements = KtfJvmSupport::array_elements_raw(&screen.pixels)?;
        write_generic(core, buf, elements - INDIRECT_DATA_OFFSET)?;
        Ok(Some(WIPICFramebuffer {
            width: screen.width as u32,
            height: screen.height as u32,
            bpl: screen.stride as u32,
            bpp: u16::BITS,
            buf: WIPICIndirectPtr(buf),
        }))
    }

    fn alloc(core: &mut ArmCore, size: WIPICWord) -> Result<WIPICIndirectPtr> {
        let ptr = Allocator::alloc(core, size + 12)?; // all allocation has indirect pointer
        write_generic(core, ptr, ptr + 4)?;
        write_generic(core, ptr + 4, size)?;
        core.write_bytes(ptr + 12, &vec![0; size as usize])?;

        Ok(WIPICIndirectPtr(ptr))
    }

    fn live_allocation(core: &ArmCore, memory: WIPICIndirectPtr) -> Result<Option<WIPICAllocation>> {
        let [base, size]: [WIPICWord; 2] = read_generic(core, memory.0)?;
        if base != memory.0 + 4 || !Allocator::is_allocated(core, memory.0, size + 12)? {
            return Ok(None);
        }

        Ok(Some(WIPICAllocation {
            address: memory.0,
            size: size + 12,
        }))
    }

    fn data_ptr(core: &ArmCore, memory: WIPICIndirectPtr) -> Result<WIPICWord> {
        let base: WIPICWord = read_generic(core, memory.0)?;

        Ok(base + INDIRECT_DATA_OFFSET)
    }

    async fn get_resource_size(_system: &System, jvm: &Jvm, name: &str) -> Result<Option<usize>> {
        JvmSupport::resource_size(jvm, name).await
    }

    async fn read_resource(_system: &System, jvm: &Jvm, name: &str) -> Result<Vec<u8>> {
        JvmSupport::read_resource(jvm, name)
            .await?
            .ok_or_else(|| WieError::FatalError(format!("Resource disappeared before read: {name:?}")))
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;
    use core::mem::size_of;

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::Options;
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{ByteWrite, Result, read_generic};
    use wie_wipi_c::{
        WIPICContext,
        api::{graphics, kernel},
    };

    use wipi_types::wipic::{WIPICFramebuffer, WIPICGraphicsContext, WIPICIndirectPtr};

    use super::KtfWIPICContext;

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
    fn free_ignores_handles_that_are_not_live() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut context = KtfWIPICContext::new(core.clone(), system, jvm);

            // A handle freed twice, after its block went to another allocation, leaves that
            // allocation alone; so do pointers that were never handles, mapped or not.
            let memory = kernel::alloc(&mut context, 84).await.unwrap();
            kernel::free(&mut context, memory).await.unwrap();
            let raw = context.alloc_raw(96).unwrap();
            assert_eq!(raw, memory.0);
            context.write_bytes(raw, &[0x41, 0, 0x42, 0, 0x43, 0, 0x44, 0]).unwrap();
            kernel::free(&mut context, memory).await.unwrap();
            assert!(Allocator::is_allocated(&core, raw, 96).unwrap());
            kernel::free(&mut context, WIPICIndirectPtr(raw + 16)).await.unwrap();
            kernel::free(&mut context, WIPICIndirectPtr(0x10)).await.unwrap();
            assert!(Allocator::is_allocated(&core, raw, 96).unwrap());
            Ok(())
        })
    }

    #[test]
    fn null_string_pointers_do_not_read_guest_memory() -> Result<()> {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let mut core = ArmCore::new(Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut context = KtfWIPICContext::new(core, system, jvm);
            let destination = graphics::create_offscreen_framebuffer(&mut context, 16, 16).await.unwrap();
            let graphics_ctx = context.alloc_raw(size_of::<WIPICGraphicsContext>() as u32).unwrap();
            graphics::init_context(&mut context, graphics_ctx).await.unwrap();

            for length in [-1, 0, 3] {
                assert_eq!(graphics::get_string_width(&mut context, 0, 0, length).await.unwrap(), 0);
                graphics::draw_string(&mut context, destination, 0, 16, 0, length, graphics_ctx)
                    .await
                    .unwrap();
            }
            Ok(())
        })
    }
}
