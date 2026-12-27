use alloc::{boxed::Box, format, vec, vec::Vec};

use jvm::Jvm;
use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr, WIPICWord};

use wie_backend::{Event, Instant, System, canvas::Rgb565Pixel};
use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::JvmSupport;
use wie_midp::classes::javax::microedition::lcdui::Display;
use wie_util::{Result, WieError, read_generic, write_generic};
use wie_wipi_c::{ArmWIPICContext, WIPICAllocation, WIPICCarrier, api::graphics::PixelOrder};

use crate::runtime::LgtJvmSupport;

pub type LgtWIPICContext = ArmWIPICContext<LgtWIPICCarrier>;

#[derive(Clone)]
pub struct LgtWIPICCarrier;

#[async_trait::async_trait]
impl WIPICCarrier for LgtWIPICCarrier {
    const PIXEL_OPERATION_ORDER: PixelOrder = PixelOrder::DestinationFirst;

    async fn screen_framebuffer(_core: &mut ArmCore, jvm: &Jvm) -> Result<Option<WIPICFramebuffer>> {
        let screen = match Display::screen_buffer::<Rgb565Pixel>(jvm).await {
            Ok(screen) => screen,
            Err(error) => return Err(JvmSupport::to_wie_err(jvm, error).await),
        };
        // LGT handles address their data directly, so the pixel handle is the Java array's elements.
        Ok(Some(WIPICFramebuffer {
            width: screen.width as u32,
            height: screen.height as u32,
            bpl: screen.stride as u32,
            bpp: u16::BITS,
            buf: WIPICIndirectPtr(LgtJvmSupport::array_elements_raw(&**screen.pixels)),
        }))
    }

    fn alloc(core: &mut ArmCore, size: WIPICWord) -> Result<WIPICIndirectPtr> {
        let address = Allocator::alloc(core, size + size_of::<WIPICWord>() as WIPICWord)?;
        write_generic(core, address, size)?;

        Ok(WIPICIndirectPtr(address + size_of::<WIPICWord>() as WIPICWord))
    }

    fn live_allocation(core: &ArmCore, memory: WIPICIndirectPtr) -> Result<Option<WIPICAllocation>> {
        let Some(address) = memory.0.checked_sub(size_of::<WIPICWord>() as WIPICWord) else {
            return Ok(None);
        };
        let payload_size: WIPICWord = read_generic(core, address)?;
        let Some(size) = payload_size.checked_add(size_of::<WIPICWord>() as WIPICWord) else {
            return Ok(None);
        };
        if !Allocator::is_allocated(core, address, size)? {
            return Ok(None);
        }

        Ok(Some(WIPICAllocation { address, size }))
    }

    fn data_ptr(_core: &ArmCore, memory: WIPICIndirectPtr) -> Result<WIPICWord> {
        Ok(memory.0)
    }

    async fn get_resource_size(system: &System, jvm: &Jvm, name: &str) -> Result<Option<usize>> {
        if let Some(size) = JvmSupport::resource_size(jvm, name).await? {
            return Ok(Some(size));
        }

        system.filesystem().size(name).await
    }

    async fn read_resource(system: &System, jvm: &Jvm, name: &str) -> Result<Vec<u8>> {
        if let Some(data) = JvmSupport::read_resource(jvm, name).await? {
            return Ok(data);
        }

        let Some(size) = system.filesystem().size(name).await? else {
            return Err(WieError::FatalError(format!("Missing resource: {name}")));
        };
        let mut data = vec![0; size];
        let read = system.filesystem().read(name, 0, size, &mut data).await?.unwrap_or(0);
        data.truncate(read);

        Ok(data)
    }

    fn queue_timer(system: &System, _due: Instant, event: Event) {
        system.event_queue().push(event);
    }
}
