use alloc::format;
use core::mem::size_of_val;

use bytemuck::{Pod, Zeroable};
use jvm::Jvm;
use wie_backend::System;
use wie_core_arm::{Allocator, ArmCore, SvcId};
use wie_util::{Result, WieError, write_generic};
use wipi_types::{
    skt::wipic::{
        ApiLinkTable, FsApiLinkTable, GrpApiLinkTable, IoApiLinkTable, KnlApiLinkTable, MdaApiLinkTable, MiscApiLinkTable, NetApiLinkTable,
        PhnApiLinkTable, ReserveApiLinkTable, StdApiLinkTable, TermResApiLinkTable, UicApiLinkTable, UtilApiLinkTable,
    },
    wipic::{TargetPtr, WIPICDatabaseInterface, WIPICGraphicsInterface, WIPICKnlInterface, WIPICSerialInterface},
};

use super::{SVC_CATEGORY_WIPIC, handle_wipic_svc, svc_ids::WIPICSvcId};

// Each basic interface retains a callable diagnostic entry for every unsupported slot.
#[repr(u32)]
enum StubTable {
    Kernel = SVC_CATEGORY_WIPIC + 1,
    Graphics,
    Database,
    Filesystem,
    Misc,
    Network,
    Util,
    Media,
    Ui,
    Serial,
    Phone,
    TerminalResources,
    Io,
    Reserved54,
    Stdlib,
}

async fn unimplemented(core: &mut ArmCore, name: &mut &'static str, id: SvcId) -> Result<()> {
    let slot = id.0;
    let registers = [core.read_param(0)?, core.read_param(1)?, core.read_param(2)?, core.read_param(3)?];
    tracing::warn!("stub SKT WIPI-C {name} slot {slot}, r0-r3={registers:#x?}");
    Err(WieError::Unimplemented(format!("SKT WIPI-C {name} slot {slot}")))
}

fn write_interface<T: Pod>(core: &mut ArmCore, group: StubTable, name: &'static str, mut table: T) -> Result<u32> {
    let category = group as u32;
    core.register_svc_handler(category, unimplemented, &name)?;
    let entries: &mut [TargetPtr] = bytemuck::cast_slice_mut(core::slice::from_mut(&mut table));
    for (slot, pointer) in entries.iter_mut().enumerate() {
        if *pointer == 0 {
            *pointer = core.make_svc_stub(category, slot as u32)?;
        }
    }
    let address = Allocator::alloc(core, size_of_val(&table) as u32)?;
    write_generic(core, address, table)?;
    Ok(address)
}

pub fn install_wipic_interfaces(core: &mut ArmCore, system: &System, jvm: &Jvm, root: u32) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_WIPIC, handle_wipic_svc, &(system.clone(), jvm.clone()))?;
    let kernel = KnlApiLinkTable {
        common: WIPICKnlInterface {
            printk: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Printk as u32)?,
            sprintk: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Sprintk as u32)?,
            exit: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Exit as u32)?,
            get_cur_program_id: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetCurProgramId as u32)?,
            create_shared_buf: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::CreateSharedBuf as u32)?,
            destroy_shared_buf: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::DestroySharedBuf as u32)?,
            get_shared_buf: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetSharedBuf as u32)?,
            alloc: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Alloc as u32)?,
            calloc: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Calloc as u32)?,
            free: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Free as u32)?,
            get_total_memory: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetTotalMemory as u32)?,
            get_free_memory: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetFreeMemory as u32)?,
            def_timer: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::DefTimer as u32)?,
            set_timer: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::SetTimer as u32)?,
            unset_timer: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::UnsetTimer as u32)?,
            current_time: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::CurrentTime as u32)?,
            get_system_property: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetSystemProperty as u32)?,
            get_resource_id: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetResourceId as u32)?,
            get_resource: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetResource as u32)?,
            reserved5: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Reserved5 as u32)?,
            get_platform_version: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetPlatformVersion as u32)?,
            ..Zeroable::zeroed()
        },
        ..Zeroable::zeroed()
    };
    let graphics = GrpApiLinkTable {
        common: WIPICGraphicsInterface {
            get_image_property: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetImageProperty as u32)?,
            get_image_framebuffer: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetImageFramebuffer as u32)?,
            get_screen_framebuffer: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetScreenFramebuffer as u32)?,
            destroy_offscreen_framebuffer: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::DestroyOffscreenFramebuffer as u32)?,
            create_offscreen_framebuffer: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::CreateOffscreenFramebuffer as u32)?,
            init_context: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::InitContext as u32)?,
            set_context: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::SetContext as u32)?,
            get_context: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetContext as u32)?,
            put_pixel: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::PutPixel as u32)?,
            draw_line: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::DrawLine as u32)?,
            draw_rect: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::DrawRect as u32)?,
            fill_rect: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FillRect as u32)?,
            copy_frame_buffer: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::CopyFrameBuffer as u32)?,
            draw_image: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::DrawImage as u32)?,
            copy_area: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::CopyArea as u32)?,
            draw_string: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::DrawString as u32)?,
            flush_lcd: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FlushLcd as u32)?,
            get_pixel_from_rgb: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetPixelFromRgb as u32)?,
            get_rgb_from_pixel: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetRgbFromPixel as u32)?,
            get_display_info: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetDisplayInfo as u32)?,
            repaint: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Repaint as u32)?,
            get_font: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetFont as u32)?,
            get_font_height: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetFontHeight as u32)?,
            get_font_ascent: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetFontAscent as u32)?,
            get_font_descent: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetFontDescent as u32)?,
            get_string_width: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetStringWidth as u32)?,
            create_image: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::CreateImage as u32)?,
            destroy_image: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::DestroyImage as u32)?,
            post_event: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::PostEvent as u32)?,
            set_clone_screen_framebuffer: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::SetCloneScreenFramebuffer as u32)?,
            ..Zeroable::zeroed()
        },
        ..Zeroable::zeroed()
    };
    let filesystem = FsApiLinkTable {
        open: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FsOpen as u32)?,
        read: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FsRead as u32)?,
        write: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FsWrite as u32)?,
        close: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FsClose as u32)?,
        seek: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FsSeek as u32)?,
        remove: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FsRemove as u32)?,
        is_exist: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FsExists as u32)?,
        tell: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::FsTell as u32)?,
        ..Zeroable::zeroed()
    };
    let misc = MiscApiLinkTable {
        back_light: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::BackLight as u32)?,
        ..Zeroable::zeroed()
    };
    let media = MdaApiLinkTable {
        clip_create: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipCreate as u32)?,
        clip_free: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipFree as u32)?,
        clip_get_type: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipGetType as u32)?,
        clip_put_data: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipPutData as u32)?,
        clip_get_data: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipGetData as u32)?,
        clip_clear_data: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipClearData as u32)?,
        clip_set_position: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipSetPosition as u32)?,
        clip_get_volume: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipGetVolume as u32)?,
        clip_set_volume: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipSetVolume as u32)?,
        play: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Play as u32)?,
        pause: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Pause as u32)?,
        resume: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Resume as u32)?,
        stop: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Stop as u32)?,
        record: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Record as u32)?,
        get_volume: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetVolume as u32)?,
        set_volume: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::SetVolume as u32)?,
        vibrator: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Vibrator as u32)?,
        set_mute_state: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::SetMuteState as u32)?,
        get_mute_state: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::GetMuteState as u32)?,
        clip_get_info: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::ClipGetInfo as u32)?,
        ..Zeroable::zeroed()
    };
    let stdlib = StdApiLinkTable {
        strcpy: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Strcpy as u32)?,
        strncpy: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Strncpy as u32)?,
        strcat: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Strcat as u32)?,
        strcmp: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Strcmp as u32)?,
        strstr: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Strstr as u32)?,
        strlen: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Strlen as u32)?,
        memcpy: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Memcpy as u32)?,
        memmove: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Memmove as u32)?,
        memset: core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICSvcId::Memset as u32)?,
        ..Zeroable::zeroed()
    };
    let links = ApiLinkTable {
        kernel: write_interface(core, StubTable::Kernel, "kernel", kernel)?,
        graphics: write_interface(core, StubTable::Graphics, "graphics", graphics)?,
        database: write_interface(core, StubTable::Database, "database", WIPICDatabaseInterface::zeroed())?,
        filesystem: write_interface(core, StubTable::Filesystem, "filesystem", filesystem)?,
        misc: write_interface(core, StubTable::Misc, "misc", misc)?,
        network: write_interface(core, StubTable::Network, "network", NetApiLinkTable::zeroed())?,
        util: write_interface(core, StubTable::Util, "util", UtilApiLinkTable::zeroed())?,
        media: write_interface(core, StubTable::Media, "media", media)?,
        ui: write_interface(core, StubTable::Ui, "UI", UicApiLinkTable::zeroed())?,
        serial: write_interface(core, StubTable::Serial, "serial", WIPICSerialInterface::zeroed())?,
        phone: write_interface(core, StubTable::Phone, "phone", PhnApiLinkTable::zeroed())?,
        terminal_resources: write_interface(core, StubTable::TerminalResources, "terminal resources", TermResApiLinkTable::zeroed())?,
        io: write_interface(core, StubTable::Io, "IO", IoApiLinkTable::zeroed())?,
        reserved54: write_interface(core, StubTable::Reserved54, "reserved", ReserveApiLinkTable::zeroed())?,
        stdlib: write_interface(core, StubTable::Stdlib, "standard library", stdlib)?,
        ..Zeroable::zeroed()
    };
    write_generic(core, root, links)
}
