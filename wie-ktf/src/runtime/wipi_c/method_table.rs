use alloc::{format, vec, vec::Vec};

use wipi_types::{
    ktf::wipic::WIPICFsInterface,
    wipic::{WIPICError, WIPICGraphicsInterface, WIPICKnlInterface, WIPICWord},
};

use wie_core_arm::ArmCore;
use wie_util::{Result, WieError};
use wie_wipi_c::{
    MethodImpl, WIPICContext, WIPICMethodBody, WIPICMethodResult,
    api::{
        database, fs, graphics, im, kernel, media,
        micro3d::{act_table, atrans3i, figure, render, texture, util3d, vec3i},
        misc, net, uic, util,
    },
};

use crate::runtime::{
    SVC_CATEGORY_INIT, SVC_CATEGORY_WIPIC,
    svc_ids::{InitSvcId, WIPICFsMethodId, WIPICGraphicsMethodId, WIPICKernelMethodId, WIPICTableId},
    wipi_c::{plugin, user_memory},
};

fn gen_stub(id: WIPICWord, name: &'static str) -> WIPICMethodBody {
    let body = move |_: &mut dyn WIPICContext| async move { Err::<(), _>(WieError::Unimplemented(format!("{id}: {name}"))) };

    body.into_body()
}

pub fn get_kernel_interface(core: &mut ArmCore) -> Result<WIPICKnlInterface> {
    let table_id = WIPICTableId::Kernel;

    Ok(WIPICKnlInterface {
        printk: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Printk))?,
        sprintk: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Sprintk))?,
        get_exec_names: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetExecNames))?,
        execute: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Execute))?,
        mexecute: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Mexecute))?,
        load: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Load))?,
        mload: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Mload))?,
        exit: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Exit))?,
        program_stop: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::ProgramStop))?,
        get_cur_program_id: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetCurProgramId))?,
        get_parent_program_id: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetParentProgramId))?,
        get_app_manager_id: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetAppManagerId))?,
        get_program_info: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetProgramInfo))?,
        get_access_level: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetAccessLevel))?,
        get_program_name: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetProgramName))?,
        create_shared_buf: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::CreateSharedBuf))?,
        destroy_shared_buf: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::DestroySharedBuf))?,
        get_shared_buf: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetSharedBuf))?,
        get_shared_buf_size: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetSharedBufSize))?,
        resize_shared_buf: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::ResizeSharedBuf))?,
        alloc: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Alloc))?,
        calloc: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Calloc))?,
        free: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Free))?,
        get_total_memory: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetTotalMemory))?,
        get_free_memory: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetFreeMemory))?,
        def_timer: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::DefTimer))?,
        set_timer: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::SetTimer))?,
        unset_timer: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::UnsetTimer))?,
        current_time: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::CurrentTime))?,
        get_system_property: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetSystemProperty))?,
        set_system_property: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::SetSystemProperty))?,
        get_resource_id: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetResourceId))?,
        get_resource: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetResource))?,
        reserved1: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved1))?,
        reserved2: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved2))?,
        reserved3: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved3))?,
        reserved4: core.make_svc_stub(SVC_CATEGORY_INIT, InitSvcId::GetInterface)?,
        reserved5: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved5))?,
        reserved6: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved6))?,
        reserved7: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved7))?,
        reserved8: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved8))?,
        reserved9: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved9))?,
        reserved10: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved10))?,
        reserved11: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved11))?,
        send_message: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::SendMessage))?,
        set_timer_ex: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::SetTimerEx))?,
        get_system_state: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetSystemState))?,
        create_system_progress_bar: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::CreateSystemProgressBar))?,
        set_system_progress_bar: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::SetSystemProgressBar))?,
        destroy_system_progress_bar: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::DestroySystemProgressBar))?,
        execute_ex: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::ExecuteEx))?,
        get_proc_address: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetProcAddress))?,
        unload: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Unload))?,
        create_sys_message_box: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::CreateSysMessageBox))?,
        destroy_sys_message_box: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::DestroySysMessageBox))?,
        get_program_id_list: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetProgramIdList))?,
        get_program_info2: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetProgramInfo2))?,
        reserved12: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved12))?,
        reserved13: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::Reserved13))?,
        create_app_private_area: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::CreateAppPrivateArea))?,
        get_app_private_area: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetAppPrivateArea))?,
        create_lib_private_area: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::CreateLibPrivateArea))?,
        get_lib_private_area: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetLibPrivateArea))?,
        get_platform_version: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetPlatformVersion))?,
        get_token: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICKernelMethodId::GetToken))?,
    })
}

pub fn get_graphics_interface(core: &mut ArmCore) -> Result<WIPICGraphicsInterface> {
    let table_id = WIPICTableId::Graphics;

    Ok(WIPICGraphicsInterface {
        get_image_property: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetImageProperty))?,
        get_image_framebuffer: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetImageFramebuffer))?,
        get_screen_framebuffer: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetScreenFramebuffer))?,
        destroy_offscreen_framebuffer: core.make_svc_stub(
            SVC_CATEGORY_WIPIC,
            table_id.function_id(WIPICGraphicsMethodId::DestroyOffscreenFramebuffer),
        )?,
        create_offscreen_framebuffer: core.make_svc_stub(
            SVC_CATEGORY_WIPIC,
            table_id.function_id(WIPICGraphicsMethodId::CreateOffscreenFramebuffer),
        )?,
        init_context: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::InitContext))?,
        set_context: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::SetContext))?,
        get_context: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetContext))?,
        put_pixel: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::PutPixel))?,
        draw_line: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::DrawLine))?,
        draw_rect: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::DrawRect))?,
        fill_rect: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::FillRect))?,
        copy_frame_buffer: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::CopyFrameBuffer))?,
        draw_image: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::DrawImage))?,
        copy_area: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::CopyArea))?,
        draw_arc: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::DrawArc))?,
        fill_arc: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::FillArc))?,
        draw_string: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::DrawString))?,
        draw_unicode_string: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::DrawUnicodeString))?,
        get_rgb_pixels: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetRgbPixels))?,
        set_rgb_pixels: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::SetRgbPixels))?,
        flush_lcd: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::FlushLcd))?,
        get_pixel_from_rgb: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetPixelFromRgb))?,
        get_rgb_from_pixel: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetRgbFromPixel))?,
        get_display_info: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetDisplayInfo))?,
        repaint: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::Repaint))?,
        get_font: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetFont))?,
        get_font_height: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetFontHeight))?,
        get_font_ascent: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetFontAscent))?,
        get_font_descent: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetFontDescent))?,
        get_string_width: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetStringWidth))?,
        get_unicode_string_width: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetUnicodeStringWidth))?,
        create_image: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::CreateImage))?,
        destroy_image: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::DestroyImage))?,
        decode_next_image: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::DecodeNextImage))?,
        encode_image: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::EncodeImage))?,
        post_event: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::PostEvent))?,
        handle_input: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::HandleInput))?,
        set_current_mode: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::SetCurrentMode))?,
        get_current_mode: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetCurrentMode))?,
        get_support_mode_count: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetSupportModeCount))?,
        get_supported_modes: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetSupportedModes))?,
        fill_polygon: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::FillPolygon))?,
        draw_polygon: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::DrawPolygon))?,
        show_annunciator: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::ShowAnnunciator))?,
        get_annunciator_info: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetAnnunciatorInfo))?,
        set_annunciator_icon: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::SetAnnunciatorIcon))?,
        get_idle_help_line_info: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetIdleHelpLineInfo))?,
        show_help_line: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::ShowHelpLine))?,
        get_char_glyph: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetCharGlyph))?,
        create_image_ex: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::CreateImageEx))?,
        hide_help_line: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::HideHelpLine))?,
        set_clone_screen_framebuffer: core
            .make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::SetCloneScreenFramebuffer))?,
        get_font_ex: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetFontEx))?,
        get_font_lists: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetFontLists))?,
        get_font_info: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetFontInfo))?,
        set_font_help_line: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::SetFontHelpLine))?,
        get_font_help_line: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetFontHelpLine))?,
        encode_image_ex: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::EncodeImageEx))?,
        get_image_info: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICGraphicsMethodId::GetImageInfo))?,
    })
}

pub fn get_util_method_table() -> Vec<WIPICMethodBody> {
    vec![
        util::htonl.into_body(),
        util::htons.into_body(),
        util::ntohl.into_body(),
        util::ntohs.into_body(),
        util::inet_addr.into_body(),
        util::inet_addr_str.into_body(),
        gen_stub(6, "OEMC_utilHashbySHA1"),
    ]
}

pub fn get_misc_method_table() -> Vec<WIPICMethodBody> {
    vec![
        misc::back_light.into_body(),
        gen_stub(1, "MC_miscSetLed"),
        gen_stub(2, "MC_miscGetLed"),
        gen_stub(3, "MC_miscGetLedCount"),
        gen_stub(4, "OEMC_miscGetCompassData"),
    ]
}

pub fn get_fs_interface(core: &mut ArmCore) -> Result<WIPICFsInterface> {
    let table_id = WIPICTableId::Fs;
    Ok(WIPICFsInterface {
        open: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Open))?,
        read: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Read))?,
        write: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Write))?,
        close: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Close))?,
        seek: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Seek))?,
        file_attribute: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::FileAttribute))?,
        remove: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Remove))?,
        rename: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Rename))?,
        make_directory: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::MkDir))?,
        remove_directory: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::RmDir))?,
        list: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::List))?,
        total_space: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::TotalSpace))?,
        available: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Available))?,
        set_mode: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::SetMode))?,
        get_counts: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::GetCounts))?,
        tell: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Tell))?,
        exists: core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(WIPICFsMethodId::Exists))?,
    })
}

pub fn get_uic_method_table() -> Vec<WIPICMethodBody> {
    vec![
        uic::create_application_context.into_body(),
        uic::get_class.into_body(),
        uic::create.into_body(),
        uic::destroy.into_body(),
        uic::repaint.into_body(),
        uic::paint.into_body(),
        uic::get_class_name.into_body(),
        uic::is_instance.into_body(),
        uic::handle_event.into_body(),
        uic::configure.into_body(),
        uic::get_geometry.into_body(),
        uic::set_enable.into_body(),
        gen_stub(12, "MC_uicUnk12"),
        gen_stub(13, "MC_uicUnk13"),
        uic::set_callback.into_body(),
        uic::set_event_handler.into_body(),
        uic::set_font.into_body(),
        uic::get_font.into_body(),
        uic::set_fg_color.into_body(),
        uic::set_bg_color.into_body(),
        gen_stub(20, "MC_uicSetLabel"),
        gen_stub(21, "MC_uicGetLabel"),
        gen_stub(22, "MC_uicSetLabelAlignment"),
        gen_stub(23, "MC_uicSetTimeMask"),
        gen_stub(24, "MC_uicSetTime"),
        gen_stub(25, "MC_uicSetTimeLong"),
        uic::get_time.into_body(),
        gen_stub(27, "MC_uicAddMenuItem"),
        gen_stub(28, "MC_uicGetMenuItem"),
        gen_stub(29, "MC_uicRemoveMenuItem"),
        gen_stub(30, "MC_uicSetActiveMenuItem"),
        gen_stub(31, "MC_uicGetActiveMenuItem"),
        uic::insert_text.into_body(),
        uic::delete_text.into_body(),
        uic::get_max_text_size.into_body(),
        uic::set_max_text_size.into_body(),
        uic::get_text_size.into_body(),
        uic::get_text.into_body(),
        gen_stub(38, "MC_uicAddListItem"),
        gen_stub(39, "MC_uicGetListItem"),
        gen_stub(40, "MC_uicRemoveListItem"),
        gen_stub(41, "MC_uicSetActiveListItem"),
        gen_stub(42, "MC_uicGetActiveListItem"),
        uic::get_cursor_position.into_body(),
        uic::set_cursor_position.into_body(),
        gen_stub(45, "OEMC_uicSetLineGap"),
        gen_stub(46, "OEMC_uicGetLineGap"),
    ]
}

pub fn get_media_method_table() -> Vec<WIPICMethodBody> {
    vec![
        media::clip_create.into_body(),
        gen_stub(1, "MC_mdaUnk1"),
        gen_stub(2, "MC_mdaUnk2"),
        media::clip_free.into_body(),
        media::clip_put_data.into_body(),
        gen_stub(5, "MC_mdaUnk5"),
        gen_stub(6, "MC_mdaUnk6"),
        media::unk7.into_body(),
        media::play.into_body(),
        media::pause.into_body(),
        media::resume.into_body(),
        media::stop.into_body(),
        gen_stub(12, "MC_mdaUnk12"),
        gen_stub(13, "MC_mdaUnk13"),
        media::get_volume.into_body(),
        media::set_volume.into_body(),
        media::vibrator.into_body(),
        media::unk17.into_body(),
        media::unk18.into_body(),
        gen_stub(19, "MC_mdaUnk19"),
        gen_stub(20, "MC_mdaUnk20"),
        gen_stub(21, "MC_mdaUnk21"),
        gen_stub(22, "MC_mdaUnk22"),
        gen_stub(23, "MC_mdaUnk23"),
        gen_stub(24, "MC_mdaUnk24"),
        media::clip_get_volume.into_body(),
        media::clip_set_volume.into_body(),
    ]
}

async fn net_reserved1(_: &mut dyn WIPICContext, fd: i32, address: u32, port: u32, a3: u32, cb: u32, param: u32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netReserved1({fd}, {address:#x}, {port}, {a3:#x}, {cb:#x}, {param:#x})");
    Err(WIPICError::Error.into())
}

async fn net_reserved2(_: &mut dyn WIPICContext, fd: i32, buffer: u32, length: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netReserved2({fd}, {buffer:#x}, {length})");
    Err(WIPICError::Error.into())
}

async fn net_reserved3(_: &mut dyn WIPICContext, fd: i32, buffer: u32, length: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netReserved3({fd}, {buffer:#x}, {length})");
    Err(WIPICError::Error.into())
}

async fn net_reserved4(_: &mut dyn WIPICContext, fd: i32) -> Result<()> {
    tracing::warn!("stub MC_netReserved4({fd})");
    Ok(())
}

async fn net_reserved5(_: &mut dyn WIPICContext, address: u32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub MC_netReserved5({address:#x})");
    Err(WIPICError::Error.into())
}

pub fn get_net_method_table() -> Vec<WIPICMethodBody> {
    vec![
        net::connect.into_body(),
        net::close.into_body(),
        net::socket.into_body(),
        net::socket_connect.into_body(),
        net::socket_write.into_body(),
        net::socket_read.into_body(),
        net::socket_close.into_body(),
        gen_stub(7, "MC_netSocketBind"),
        gen_stub(8, "MC_netGetMaxPacketLength"),
        net::socket_send_to.into_body(),
        net::socket_rcv_from.into_body(),
        net::get_host_addr.into_body(),
        gen_stub(12, "MC_netSocketAccept"),
        net::set_read_callback.into_body(),
        net::set_write_callback.into_body(),
        net::http_open.into_body(),
        net::http_connect.into_body(),
        gen_stub(17, "MC_netHttpSetRequestMethod"),
        gen_stub(18, "MC_netHttpGetRequestMethod"),
        gen_stub(19, "MC_netHttpSetRequestProperty"),
        gen_stub(20, "MC_netHttpGetRequestProperty"),
        gen_stub(21, "MC_netHttpSetProxy"),
        gen_stub(22, "MC_netHttpGetProxy"),
        gen_stub(23, "MC_netHttpGetResponseCode"),
        gen_stub(24, "MC_netHttpGetResponseMessage"),
        gen_stub(25, "MC_netHttpGetHeaderField"),
        gen_stub(26, "MC_netHttpGetLength"),
        gen_stub(27, "MC_netHttpGetType"),
        gen_stub(28, "MC_netHttpGetEncoding"),
        net::http_close.into_body(),
        net_reserved1.into_body(),
        net_reserved2.into_body(),
        net_reserved3.into_body(),
        net_reserved4.into_body(),
        net_reserved5.into_body(),
        gen_stub(35, "MC_netReserved6"),
        gen_stub(36, "MC_netReserved7"),
        gen_stub(37, "MC_netReserved8"),
        gen_stub(38, "MC_netReserved9"),
        gen_stub(39, "MC_netReserved10"),
        gen_stub(40, "MC_netReserved11"),
        gen_stub(41, "MC_netReserved12"),
        gen_stub(42, "MC_netReserved13"),
    ]
}

fn gen_unk_stub(id: u32, index: u32) -> WIPICMethodBody {
    let body = move |_: &mut dyn WIPICContext| async move {
        tracing::warn!("stub unk{id}-{index}");
        Ok::<u32, WieError>(0)
    };

    body.into_body()
}

pub fn get_im_method_table() -> Vec<WIPICMethodBody> {
    vec![
        im::handle_input.into_body(),
        im::set_current_mode.into_body(),
        im::get_current_mode.into_body(),
        im::get_support_mode_count.into_body(),
        im::get_supported_modes.into_body(),
    ]
}

pub fn get_database_method_table() -> Vec<WIPICMethodBody> {
    vec![
        database::open.into_body(),
        database::close.into_body(),
        database::delete.into_body(),
        database::insert_record.into_body(),
        database::select_record.into_body(),
        database::update_record.into_body(),
        database::delete_record.into_body(),
        database::list_records.into_body(),
        database::sort_records.into_body(),
        database::get_access_mode.into_body(),
        database::get_number_of_records.into_body(),
        database::get_record_size.into_body(),
        gen_stub(12, "MC_dbListDataBases"),
    ]
}

pub fn get_plugin_method_table() -> Vec<WIPICMethodBody> {
    let mut table = get_stub_method_table(5);
    table[18] = plugin::unk18.into_body();
    table[19] = plugin::unk19.into_body();

    table
}

pub fn get_user_memory_method_table() -> Vec<WIPICMethodBody> {
    vec![
        user_memory::reset.into_body(),
        user_memory::alloc.into_body(),
        gen_stub(2, "MXUserMemInterf"),
        gen_stub(3, "MXUserMemInterf"),
    ]
}

pub fn get_micro3d_method_table() -> Vec<WIPICMethodBody> {
    vec![
        act_table::initialize.into_body(),
        act_table::finalize.into_body(),
        act_table::load_mtra_data.into_body(),
        gen_stub(3, "OEMC_Micro3D_ActTable_getNumActions"),
        act_table::get_num_frames.into_body(),
        act_table::is_locked.into_body(),
        atrans3i::set.into_body(),
        atrans3i::set_identity.into_body(),
        atrans3i::trans_point.into_body(),
        atrans3i::multiply.into_body(),
        atrans3i::multiply2.into_body(),
        atrans3i::set_rotate_x.into_body(),
        atrans3i::set_rotate_y.into_body(),
        atrans3i::set_rotate_z.into_body(),
        atrans3i::set_rotate_v.into_body(),
        atrans3i::set_view_trans.into_body(),
        gen_stub(16, "OEMC_Micro3D_Atrans3i_normalize"),
        gen_stub(17, "OEMC_Micro3D_Atrans3iArray_initialize"),
        gen_stub(18, "OEMC_Micro3D_Atrans3iArray_finalize"),
        gen_stub(19, "OEMC_Micro3D_Atrans3iArray_set"),
        gen_stub(20, "OEMC_Micro3D_Atrans3iArray_isLocked"),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 21),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 22),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 23),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 24),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 25),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 26),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 27),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 28),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 29),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 30),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 31),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 32),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 33),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 34),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 35),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 36),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 37),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 38),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 39),
        figure::initialize.into_body(),
        figure::finalize.into_body(),
        figure::load_mbac_data.into_body(),
        figure::set_posture.into_body(),
        gen_stub(44, "OEMC_Micro3D_Figure_setPattern"),
        gen_stub(45, "OEMC_Micro3D_Figure_getPattern"),
        gen_stub(46, "OEMC_Micro3D_Figure_getNumPatterns"),
        figure::is_locked.into_body(),
        render::initialize.into_body(),
        render::finalize.into_body(),
        render::set_vram.into_body(),
        render::set_vram_giga.into_body(),
        render::set_clip_rect.into_body(),
        render::set_view_trans.into_body(),
        render::set_screen_center.into_body(),
        render::set_perspective_fov.into_body(),
        gen_stub(56, "OEMC_Micro3D_Render_setPerspectiveWH"),
        gen_stub(57, "OEMC_Micro3D_Render_setOrthographicScale"),
        render::set_orthographic_wh.into_body(),
        render::set_attribute.into_body(),
        render::get_attribute.into_body(),
        render::set_ambient_light.into_body(),
        render::set_direction_light.into_body(),
        render::set_sphere_texture.into_body(),
        gen_stub(64, "OEMC_Micro3D_Render_setToonParam"),
        render::set_texture.into_body(),
        gen_stub(66, "OEMC_Micro3D_Render_setTextureArray"),
        render::flush.into_body(),
        render::draw_figure.into_body(),
        gen_stub(69, "OEMC_Micro3D_Render_drawFigure_v2"),
        gen_stub(70, "OEMC_Micro3D_Render_setTextureIndex"),
        gen_stub(71, "OEMC_Micro3D_Render_setViewTransArray"),
        gen_stub(72, "OEMC_Micro3D_Render_setViewTransIndex"),
        render::draw_primitive.into_body(),
        render::draw_command_list.into_body(),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 75),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 76),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 77),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 78),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 79),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 80),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 81),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 82),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 83),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 84),
        gen_unk_stub(WIPICTableId::Micro3D as u32, 85),
        texture::initialize.into_body(),
        texture::finalize.into_body(),
        texture::load_bmp_data.into_body(),
        gen_stub(89, "OEMC_Micro3D_Texture_isSphereTexture"),
        texture::is_locked.into_body(),
        util3d::i_sqrt.into_body(),
        util3d::sin12.into_body(),
        util3d::cos12.into_body(),
        gen_stub(94, "OEMC_Micro3D_Util3D_getVersion"),
        gen_stub(95, "OEMC_Micro3D_Vec3i_dot"),
        gen_stub(96, "OEMC_Micro3D_Vec3i_cross"),
        vec3i::cross2.into_body(),
        vec3i::normalize12.into_body(),
    ]
}

pub fn get_mn_method_table() -> Vec<WIPICMethodBody> {
    vec![
        kernel::printk.into_body(),
        kernel::sprintk.into_body(),
        kernel::execute.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 3),
        kernel::load.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 5),
        kernel::exit.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 7),
        kernel::get_exec_names.into_body(),
        kernel::def_timer.into_body(),
        kernel::set_timer.into_body(),
        kernel::unset_timer.into_body(),
        kernel::create_shared_buf.into_body(),
        kernel::get_shared_buf.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 14),
        gen_unk_stub(WIPICTableId::Mn as u32, 15),
        kernel::alloc.into_body(),
        kernel::calloc.into_body(),
        kernel::free.into_body(),
        kernel::get_total_memory.into_body(),
        kernel::get_free_memory.into_body(),
        kernel::get_cur_program_id.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 22),
        gen_unk_stub(WIPICTableId::Mn as u32, 23),
        gen_unk_stub(WIPICTableId::Mn as u32, 24),
        kernel::get_access_level.into_body(),
        kernel::get_program_name.into_body(),
        kernel::current_time.into_body(),
        kernel::get_system_property.into_body(),
        kernel::set_system_property.into_body(),
        kernel::get_resource_id.into_body(),
        kernel::get_resource.into_body(),
        graphics::get_image_property.into_body(),
        graphics::get_image_framebuffer.into_body(),
        graphics::get_screen_framebuffer.into_body(),
        graphics::destroy_offscreen_framebuffer.into_body(),
        graphics::create_offscreen_framebuffer.into_body(),
        graphics::init_context.into_body(),
        graphics::set_context.into_body(),
        graphics::get_context.into_body(),
        graphics::put_pixel.into_body(),
        graphics::draw_line.into_body(),
        graphics::draw_rect.into_body(),
        graphics::fill_rect.into_body(),
        graphics::copy_frame_buffer.into_body(),
        graphics::draw_image.into_body(),
        graphics::copy_area.into_body(),
        graphics::draw_arc.into_body(),
        graphics::fill_arc.into_body(),
        graphics::draw_string.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 50),
        graphics::get_rgb_pixels.into_body(),
        graphics::set_rgb_pixels.into_body(),
        graphics::flush_lcd.into_body(),
        graphics::get_pixel_from_rgb.into_body(),
        graphics::get_display_info.into_body(),
        graphics::repaint.into_body(),
        graphics::get_font.into_body(),
        graphics::get_font_height.into_body(),
        graphics::get_font_ascent.into_body(),
        graphics::get_font_descent.into_body(),
        graphics::get_string_width.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 62),
        graphics::create_image.into_body(),
        graphics::destroy_image.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 65),
        gen_unk_stub(WIPICTableId::Mn as u32, 66),
        gen_unk_stub(WIPICTableId::Mn as u32, 67),
        gen_unk_stub(WIPICTableId::Mn as u32, 68),
        gen_unk_stub(WIPICTableId::Mn as u32, 69),
        gen_unk_stub(WIPICTableId::Mn as u32, 70),
        gen_unk_stub(WIPICTableId::Mn as u32, 71),
        gen_unk_stub(WIPICTableId::Mn as u32, 72),
        gen_unk_stub(WIPICTableId::Mn as u32, 73),
        gen_unk_stub(WIPICTableId::Mn as u32, 74),
        gen_unk_stub(WIPICTableId::Mn as u32, 75),
        gen_unk_stub(WIPICTableId::Mn as u32, 76),
        gen_unk_stub(WIPICTableId::Mn as u32, 77),
        gen_unk_stub(WIPICTableId::Mn as u32, 78),
        gen_unk_stub(WIPICTableId::Mn as u32, 79),
        gen_unk_stub(WIPICTableId::Mn as u32, 80),
        gen_unk_stub(WIPICTableId::Mn as u32, 81),
        gen_unk_stub(WIPICTableId::Mn as u32, 82),
        gen_unk_stub(WIPICTableId::Mn as u32, 83),
        gen_unk_stub(WIPICTableId::Mn as u32, 84),
        gen_unk_stub(WIPICTableId::Mn as u32, 85),
        gen_unk_stub(WIPICTableId::Mn as u32, 86),
        gen_unk_stub(WIPICTableId::Mn as u32, 87),
        gen_unk_stub(WIPICTableId::Mn as u32, 88),
        gen_unk_stub(WIPICTableId::Mn as u32, 89),
        gen_unk_stub(WIPICTableId::Mn as u32, 90),
        gen_unk_stub(WIPICTableId::Mn as u32, 91),
        gen_unk_stub(WIPICTableId::Mn as u32, 92),
        gen_unk_stub(WIPICTableId::Mn as u32, 93),
        gen_unk_stub(WIPICTableId::Mn as u32, 94),
        gen_unk_stub(WIPICTableId::Mn as u32, 95),
        gen_unk_stub(WIPICTableId::Mn as u32, 96),
        gen_unk_stub(WIPICTableId::Mn as u32, 97),
        gen_unk_stub(WIPICTableId::Mn as u32, 98),
        gen_unk_stub(WIPICTableId::Mn as u32, 99),
        gen_unk_stub(WIPICTableId::Mn as u32, 100),
        gen_unk_stub(WIPICTableId::Mn as u32, 101),
        gen_unk_stub(WIPICTableId::Mn as u32, 102),
        gen_unk_stub(WIPICTableId::Mn as u32, 103),
        gen_unk_stub(WIPICTableId::Mn as u32, 104),
        gen_unk_stub(WIPICTableId::Mn as u32, 105),
        gen_unk_stub(WIPICTableId::Mn as u32, 106),
        gen_unk_stub(WIPICTableId::Mn as u32, 107),
        gen_unk_stub(WIPICTableId::Mn as u32, 108),
        gen_unk_stub(WIPICTableId::Mn as u32, 109),
        gen_unk_stub(WIPICTableId::Mn as u32, 110),
        gen_unk_stub(WIPICTableId::Mn as u32, 111),
        gen_unk_stub(WIPICTableId::Mn as u32, 112),
        gen_unk_stub(WIPICTableId::Mn as u32, 113),
        gen_unk_stub(WIPICTableId::Mn as u32, 114),
        gen_unk_stub(WIPICTableId::Mn as u32, 115),
        net::connect.into_body(),
        net::close.into_body(),
        net::socket.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 119),
        net::socket_connect.into_body(),
        net::socket_write.into_body(),
        net::socket_read.into_body(),
        net::socket_send_to.into_body(),
        net::socket_rcv_from.into_body(),
        net::set_write_callback.into_body(),
        net::set_read_callback.into_body(),
        net::socket_close.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 128),
        net::get_host_addr.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 130),
        gen_unk_stub(WIPICTableId::Mn as u32, 131),
        gen_unk_stub(WIPICTableId::Mn as u32, 132),
        gen_unk_stub(WIPICTableId::Mn as u32, 133),
        gen_unk_stub(WIPICTableId::Mn as u32, 134),
        gen_unk_stub(WIPICTableId::Mn as u32, 135),
        gen_unk_stub(WIPICTableId::Mn as u32, 136),
        gen_unk_stub(WIPICTableId::Mn as u32, 137),
        gen_unk_stub(WIPICTableId::Mn as u32, 138),
        gen_unk_stub(WIPICTableId::Mn as u32, 139),
        gen_unk_stub(WIPICTableId::Mn as u32, 140),
        gen_unk_stub(WIPICTableId::Mn as u32, 141),
        gen_unk_stub(WIPICTableId::Mn as u32, 142),
        gen_unk_stub(WIPICTableId::Mn as u32, 143),
        gen_unk_stub(WIPICTableId::Mn as u32, 144),
        gen_unk_stub(WIPICTableId::Mn as u32, 145),
        gen_unk_stub(WIPICTableId::Mn as u32, 146),
        util::htonl.into_body(),
        util::htons.into_body(),
        util::ntohl.into_body(),
        util::ntohs.into_body(),
        util::inet_addr.into_body(),
        util::inet_addr_str.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 153),
        gen_unk_stub(WIPICTableId::Mn as u32, 154),
        gen_unk_stub(WIPICTableId::Mn as u32, 155),
        gen_unk_stub(WIPICTableId::Mn as u32, 156),
        gen_unk_stub(WIPICTableId::Mn as u32, 157),
        gen_unk_stub(WIPICTableId::Mn as u32, 158),
        gen_unk_stub(WIPICTableId::Mn as u32, 159),
        fs::open.into_body(),
        fs::read.into_body(),
        fs::write.into_body(),
        fs::close.into_body(),
        fs::seek.into_body(),
        fs::file_attribute.into_body(),
        fs::remove.into_body(),
        fs::rename.into_body(),
        fs::make_directory.into_body(),
        fs::remove_directory.into_body(),
        fs::list.into_body(),
        fs::total_space.into_body(),
        fs::available.into_body(),
        media::clip_create.into_body(),
        media::clip_free.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 175),
        media::clip_get_type.into_body(),
        media::clip_put_data.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 178),
        gen_unk_stub(WIPICTableId::Mn as u32, 179),
        media::clip_get_data.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 181),
        media::clip_clear_data.into_body(),
        media::play.into_body(),
        media::pause.into_body(),
        media::resume.into_body(),
        media::stop.into_body(),
        media::record.into_body(),
        media::get_volume.into_body(),
        media::set_volume.into_body(),
        media::vibrator.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 191),
        gen_unk_stub(WIPICTableId::Mn as u32, 192),
        gen_unk_stub(WIPICTableId::Mn as u32, 193),
        gen_unk_stub(WIPICTableId::Mn as u32, 194),
        gen_unk_stub(WIPICTableId::Mn as u32, 195),
        gen_unk_stub(WIPICTableId::Mn as u32, 196),
        gen_unk_stub(WIPICTableId::Mn as u32, 197),
        gen_unk_stub(WIPICTableId::Mn as u32, 198),
        gen_unk_stub(WIPICTableId::Mn as u32, 199),
        gen_unk_stub(WIPICTableId::Mn as u32, 200),
        gen_unk_stub(WIPICTableId::Mn as u32, 201),
        gen_unk_stub(WIPICTableId::Mn as u32, 202),
        gen_unk_stub(WIPICTableId::Mn as u32, 203),
        gen_unk_stub(WIPICTableId::Mn as u32, 204),
        gen_unk_stub(WIPICTableId::Mn as u32, 205),
        gen_unk_stub(WIPICTableId::Mn as u32, 206),
        gen_unk_stub(WIPICTableId::Mn as u32, 207),
        gen_unk_stub(WIPICTableId::Mn as u32, 208),
        gen_unk_stub(WIPICTableId::Mn as u32, 209),
        gen_unk_stub(WIPICTableId::Mn as u32, 210),
        gen_unk_stub(WIPICTableId::Mn as u32, 211),
        gen_unk_stub(WIPICTableId::Mn as u32, 212),
        gen_unk_stub(WIPICTableId::Mn as u32, 213),
        gen_unk_stub(WIPICTableId::Mn as u32, 214),
        gen_unk_stub(WIPICTableId::Mn as u32, 215),
        gen_unk_stub(WIPICTableId::Mn as u32, 216),
        gen_unk_stub(WIPICTableId::Mn as u32, 217),
        gen_unk_stub(WIPICTableId::Mn as u32, 218),
        misc::back_light.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 220),
        gen_unk_stub(WIPICTableId::Mn as u32, 221),
        gen_unk_stub(WIPICTableId::Mn as u32, 222),
        gen_unk_stub(WIPICTableId::Mn as u32, 223),
        net_reserved1.into_body(),
        net_reserved2.into_body(),
        net_reserved3.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 227),
        media::clip_get_volume.into_body(),
        media::clip_set_volume.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 230),
        gen_unk_stub(WIPICTableId::Mn as u32, 231),
        media::get_mute_state.into_body(),
        media::set_mute_state.into_body(),
        gen_unk_stub(WIPICTableId::Mn as u32, 234),
        gen_unk_stub(WIPICTableId::Mn as u32, 235),
    ]
}

async fn unk_screen_flush(context: &mut dyn WIPICContext) -> Result<()> {
    tracing::debug!("KTF unk_screen_flush()");
    let framebuffer = graphics::get_screen_framebuffer(context, 0).await?;
    let width = graphics::get_framebuffer_width(context, framebuffer).await? as u32;
    let height = graphics::get_framebuffer_height(context, framebuffer).await? as u32;
    graphics::flush_lcd(context, 0, framebuffer, 0, 0, width, height).await
}

pub fn get_unk12_method_table() -> Vec<WIPICMethodBody> {
    vec![gen_unk_stub(12, 0), unk_screen_flush.into_body(), gen_unk_stub(12, 2)]
}

pub fn get_stub_method_table(interface: WIPICWord) -> Vec<WIPICMethodBody> {
    (0..64).map(|_| gen_stub(interface, "stub")).collect::<Vec<_>>()
}

pub fn get_method_body(table_id: WIPICTableId, function_id: u16) -> Option<WIPICMethodBody> {
    match table_id {
        WIPICTableId::Kernel => match WIPICKernelMethodId::try_from(function_id).ok()? {
            WIPICKernelMethodId::Printk => Some(kernel::printk.into_body()),
            WIPICKernelMethodId::Sprintk => Some(kernel::sprintk.into_body()),
            WIPICKernelMethodId::GetExecNames => Some(kernel::get_exec_names.into_body()),
            WIPICKernelMethodId::Execute => Some(kernel::execute.into_body()),
            WIPICKernelMethodId::Mexecute => Some(kernel::mexecute.into_body()),
            WIPICKernelMethodId::Load => Some(kernel::load.into_body()),
            WIPICKernelMethodId::Mload => Some(gen_stub(6, "MC_knlMLoad")),
            WIPICKernelMethodId::Exit => Some(kernel::exit.into_body()),
            WIPICKernelMethodId::ProgramStop => Some(gen_stub(8, "MC_knlProgramStop")),
            WIPICKernelMethodId::GetCurProgramId => Some(kernel::get_cur_program_id.into_body()),
            WIPICKernelMethodId::GetParentProgramId => Some(gen_stub(10, "MC_knlGetParentProgramID")),
            WIPICKernelMethodId::GetAppManagerId => Some(gen_stub(11, "MC_knlGetAppManagerID")),
            WIPICKernelMethodId::GetProgramInfo => Some(gen_stub(12, "MC_knlGetProgramInfo")),
            WIPICKernelMethodId::GetAccessLevel => Some(kernel::get_access_level.into_body()),
            WIPICKernelMethodId::GetProgramName => Some(kernel::get_program_name.into_body()),
            WIPICKernelMethodId::CreateSharedBuf => Some(gen_stub(15, "MC_knlCreateSharedBuf")),
            WIPICKernelMethodId::DestroySharedBuf => Some(gen_stub(16, "MC_knlDestroySharedBuf")),
            WIPICKernelMethodId::GetSharedBuf => Some(kernel::get_shared_buf.into_body()),
            WIPICKernelMethodId::GetSharedBufSize => Some(gen_stub(18, "MC_knlGetSharedBufSize")),
            WIPICKernelMethodId::ResizeSharedBuf => Some(gen_stub(19, "MC_knlResizeSharedBuf")),
            WIPICKernelMethodId::Alloc => Some(kernel::alloc.into_body()),
            WIPICKernelMethodId::Calloc => Some(kernel::calloc.into_body()),
            WIPICKernelMethodId::Free => Some(kernel::free.into_body()),
            WIPICKernelMethodId::GetTotalMemory => Some(kernel::get_total_memory.into_body()),
            WIPICKernelMethodId::GetFreeMemory => Some(kernel::get_free_memory.into_body()),
            WIPICKernelMethodId::DefTimer => Some(kernel::def_timer.into_body()),
            WIPICKernelMethodId::SetTimer => Some(kernel::set_timer.into_body()),
            WIPICKernelMethodId::UnsetTimer => Some(kernel::unset_timer.into_body()),
            WIPICKernelMethodId::CurrentTime => Some(kernel::current_time.into_body()),
            WIPICKernelMethodId::GetSystemProperty => Some(kernel::get_system_property.into_body()),
            WIPICKernelMethodId::SetSystemProperty => Some(kernel::set_system_property.into_body()),
            WIPICKernelMethodId::GetResourceId => Some(kernel::get_resource_id.into_body()),
            WIPICKernelMethodId::GetResource => Some(kernel::get_resource.into_body()),
            WIPICKernelMethodId::Reserved1 => None,
            WIPICKernelMethodId::Reserved2 => Some(gen_stub(34, "MC_knlReserved2")),
            WIPICKernelMethodId::Reserved3 => Some(gen_stub(35, "MC_knlReserved3")),
            WIPICKernelMethodId::Reserved4 => None,
            WIPICKernelMethodId::Reserved5 => Some(gen_stub(37, "MC_knlReserved5")),
            WIPICKernelMethodId::Reserved6 => Some(gen_stub(38, "MC_knlReserved6")),
            WIPICKernelMethodId::Reserved7 => Some(gen_stub(39, "MC_knlReserved7")),
            WIPICKernelMethodId::Reserved8 => Some(gen_stub(40, "MC_knlReserved8")),
            WIPICKernelMethodId::Reserved9 => Some(gen_stub(41, "MC_knlReserved9")),
            WIPICKernelMethodId::Reserved10 => Some(gen_stub(42, "MC_knlReserved10")),
            WIPICKernelMethodId::Reserved11 => Some(gen_stub(43, "MC_knlReserved11")),
            WIPICKernelMethodId::SendMessage => Some(gen_stub(44, "OEMC_knlSendMessage")),
            WIPICKernelMethodId::SetTimerEx => Some(gen_stub(45, "OEMC_knlSetTimerEx")),
            WIPICKernelMethodId::GetSystemState => Some(gen_stub(46, "OEMC_knlGetSystemState")),
            WIPICKernelMethodId::CreateSystemProgressBar => Some(gen_stub(47, "OEMC_knlCreateSystemProgressBar")),
            WIPICKernelMethodId::SetSystemProgressBar => Some(gen_stub(48, "OEMC_knlSetSystemProgressBar")),
            WIPICKernelMethodId::DestroySystemProgressBar => Some(gen_stub(49, "OEMC_knlDestroySystemProgressBar")),
            WIPICKernelMethodId::ExecuteEx => Some(kernel::execute_ex.into_body()),
            WIPICKernelMethodId::GetProcAddress => Some(gen_stub(51, "OEMC_knlGetProcAddress")),
            WIPICKernelMethodId::Unload => Some(gen_stub(52, "OEMC_knlUnload")),
            WIPICKernelMethodId::CreateSysMessageBox => Some(gen_stub(53, "OEMC_knlCreateSysMessageBox")),
            WIPICKernelMethodId::DestroySysMessageBox => Some(gen_stub(54, "OEMC_knlDestroySysMessageBox")),
            WIPICKernelMethodId::GetProgramIdList => Some(gen_stub(55, "OEMC_knlGetProgramIDList")),
            WIPICKernelMethodId::GetProgramInfo2 => Some(gen_stub(56, "OEMC_knlGetProgramInfo")),
            WIPICKernelMethodId::Reserved12 => Some(gen_stub(57, "MC_knlReserved12")),
            WIPICKernelMethodId::Reserved13 => Some(gen_stub(58, "MC_knlReserved13")),
            WIPICKernelMethodId::CreateAppPrivateArea => Some(gen_stub(59, "OEMC_knlCreateAppPrivateArea")),
            WIPICKernelMethodId::GetAppPrivateArea => Some(gen_stub(60, "OEMC_knlGetAppPrivateArea")),
            WIPICKernelMethodId::CreateLibPrivateArea => Some(gen_stub(61, "OEMC_knlCreateLibPrivateArea")),
            WIPICKernelMethodId::GetLibPrivateArea => Some(gen_stub(62, "OEMC_knlGetLibPrivateArea")),
            WIPICKernelMethodId::GetPlatformVersion => Some(gen_stub(63, "OEMC_knlGetPlatformVersion")),
            WIPICKernelMethodId::GetToken => Some(gen_stub(64, "OEMC_knlGetToken")),
        },
        WIPICTableId::Mn => get_mn_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::UserMemory => get_user_memory_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Micro3D => get_micro3d_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Util => get_util_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Misc => get_misc_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Graphics => match WIPICGraphicsMethodId::try_from(function_id).ok()? {
            WIPICGraphicsMethodId::GetImageProperty => Some(graphics::get_image_property.into_body()),
            WIPICGraphicsMethodId::GetImageFramebuffer => Some(graphics::get_image_framebuffer.into_body()),
            WIPICGraphicsMethodId::GetScreenFramebuffer => Some(graphics::get_screen_framebuffer.into_body()),
            WIPICGraphicsMethodId::DestroyOffscreenFramebuffer => Some(graphics::destroy_offscreen_framebuffer.into_body()),
            WIPICGraphicsMethodId::CreateOffscreenFramebuffer => Some(graphics::create_offscreen_framebuffer.into_body()),
            WIPICGraphicsMethodId::InitContext => Some(graphics::init_context.into_body()),
            WIPICGraphicsMethodId::SetContext => Some(graphics::set_context.into_body()),
            WIPICGraphicsMethodId::GetContext => Some(graphics::get_context.into_body()),
            WIPICGraphicsMethodId::PutPixel => Some(graphics::put_pixel.into_body()),
            WIPICGraphicsMethodId::DrawLine => Some(graphics::draw_line.into_body()),
            WIPICGraphicsMethodId::DrawRect => Some(graphics::draw_rect.into_body()),
            WIPICGraphicsMethodId::FillRect => Some(graphics::fill_rect.into_body()),
            WIPICGraphicsMethodId::CopyFrameBuffer => Some(graphics::copy_frame_buffer.into_body()),
            WIPICGraphicsMethodId::DrawImage => Some(graphics::draw_image.into_body()),
            WIPICGraphicsMethodId::CopyArea => Some(graphics::copy_area.into_body()),
            WIPICGraphicsMethodId::DrawArc => Some(graphics::draw_arc.into_body()),
            WIPICGraphicsMethodId::FillArc => Some(graphics::fill_arc.into_body()),
            WIPICGraphicsMethodId::DrawString => Some(graphics::draw_string.into_body()),
            WIPICGraphicsMethodId::DrawUnicodeString => Some(gen_stub(18, "MC_grpDrawUnicodeString")),
            WIPICGraphicsMethodId::GetRgbPixels => Some(graphics::get_rgb_pixels.into_body()),
            WIPICGraphicsMethodId::SetRgbPixels => Some(graphics::set_rgb_pixels.into_body()),
            WIPICGraphicsMethodId::FlushLcd => Some(graphics::flush_lcd.into_body()),
            WIPICGraphicsMethodId::GetPixelFromRgb => Some(graphics::get_pixel_from_rgb.into_body()),
            WIPICGraphicsMethodId::GetRgbFromPixel => Some(graphics::get_rgb_from_pixel.into_body()),
            WIPICGraphicsMethodId::GetDisplayInfo => Some(graphics::get_display_info.into_body()),
            WIPICGraphicsMethodId::Repaint => Some(graphics::repaint.into_body()),
            WIPICGraphicsMethodId::GetFont => Some(graphics::get_font.into_body()),
            WIPICGraphicsMethodId::GetFontHeight => Some(graphics::get_font_height.into_body()),
            WIPICGraphicsMethodId::GetFontAscent => Some(graphics::get_font_ascent.into_body()),
            WIPICGraphicsMethodId::GetFontDescent => Some(graphics::get_font_descent.into_body()),
            WIPICGraphicsMethodId::GetStringWidth => Some(graphics::get_string_width.into_body()),
            WIPICGraphicsMethodId::GetUnicodeStringWidth => Some(gen_stub(31, "MC_grpGetUnicodeStringWidth")),
            WIPICGraphicsMethodId::CreateImage => Some(graphics::create_image.into_body()),
            WIPICGraphicsMethodId::DestroyImage => Some(graphics::destroy_image.into_body()),
            WIPICGraphicsMethodId::DecodeNextImage => Some(gen_stub(34, "MC_grpDecodeNextImage")),
            WIPICGraphicsMethodId::EncodeImage => Some(graphics::encode_image.into_body()),
            WIPICGraphicsMethodId::PostEvent => Some(graphics::post_event.into_body()),
            WIPICGraphicsMethodId::HandleInput => Some(im::handle_input.into_body()),
            WIPICGraphicsMethodId::SetCurrentMode => Some(im::set_current_mode.into_body()),
            WIPICGraphicsMethodId::GetCurrentMode => Some(im::get_current_mode.into_body()),
            WIPICGraphicsMethodId::GetSupportModeCount => Some(im::get_support_mode_count.into_body()),
            WIPICGraphicsMethodId::GetSupportedModes => Some(im::get_supported_modes.into_body()),
            WIPICGraphicsMethodId::FillPolygon => Some(graphics::fill_polygon.into_body()),
            WIPICGraphicsMethodId::DrawPolygon => Some(graphics::draw_polygon.into_body()),
            WIPICGraphicsMethodId::ShowAnnunciator => Some(graphics::show_annunciator.into_body()),
            WIPICGraphicsMethodId::GetAnnunciatorInfo => Some(graphics::get_annunciator_info.into_body()),
            WIPICGraphicsMethodId::SetAnnunciatorIcon => Some(gen_stub(46, "OEMC_grp  SetAnnunciatorIcon")),
            WIPICGraphicsMethodId::GetIdleHelpLineInfo => Some(gen_stub(47, "OEMC_grpGetIdleHelpLineInfo")),
            WIPICGraphicsMethodId::ShowHelpLine => Some(gen_stub(48, "OEMC_grpShowHelpLine")),
            WIPICGraphicsMethodId::GetCharGlyph => Some(gen_stub(49, "OEMC_grpGetCharGlyph")),
            WIPICGraphicsMethodId::CreateImageEx => Some(gen_stub(50, "OEMC_grpCreateImageEx")),
            WIPICGraphicsMethodId::HideHelpLine => Some(gen_stub(51, "OEMC_grpHideHelpLine")),
            WIPICGraphicsMethodId::SetCloneScreenFramebuffer => Some(gen_stub(52, "OEMC_grpSetCloneScreenFrameBuffer")),
            WIPICGraphicsMethodId::GetFontEx => Some(graphics::get_font_ex.into_body()),
            WIPICGraphicsMethodId::GetFontLists => Some(graphics::get_font_lists.into_body()),
            WIPICGraphicsMethodId::GetFontInfo => Some(gen_stub(55, "OEMC_grpGetFontInfo")),
            WIPICGraphicsMethodId::SetFontHelpLine => Some(gen_stub(56, "OEMC_grpSetFontHelpLine")),
            WIPICGraphicsMethodId::GetFontHelpLine => Some(gen_stub(57, "OEMC_grpGetFontHelpLine")),
            WIPICGraphicsMethodId::EncodeImageEx => Some(gen_stub(58, "OEMC_grpEncodeImageEx")),
            WIPICGraphicsMethodId::GetImageInfo => Some(gen_stub(59, "OEMC_grpGetImageInfo")),
        },
        WIPICTableId::Interface3 => get_im_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Database => get_database_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Interface5 => get_plugin_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Fs => match WIPICFsMethodId::try_from(function_id).ok()? {
            WIPICFsMethodId::Open => Some(fs::open.into_body()),
            WIPICFsMethodId::Read => Some(fs::read.into_body()),
            WIPICFsMethodId::Write => Some(fs::write.into_body()),
            WIPICFsMethodId::Close => Some(fs::close.into_body()),
            WIPICFsMethodId::Seek => Some(fs::seek.into_body()),
            WIPICFsMethodId::FileAttribute => Some(fs::file_attribute.into_body()),
            WIPICFsMethodId::Remove => Some(fs::remove.into_body()),
            WIPICFsMethodId::Rename => Some(fs::rename.into_body()),
            WIPICFsMethodId::MkDir => Some(fs::make_directory.into_body()),
            WIPICFsMethodId::RmDir => Some(fs::remove_directory.into_body()),
            WIPICFsMethodId::List => Some(fs::list.into_body()),
            WIPICFsMethodId::TotalSpace => Some(fs::total_space.into_body()),
            WIPICFsMethodId::Available => Some(fs::available.into_body()),
            WIPICFsMethodId::SetMode => Some(fs::set_mode.into_body()),
            WIPICFsMethodId::GetCounts => Some(fs::get_counts.into_body()),
            WIPICFsMethodId::Tell => Some(fs::tell.into_body()),
            WIPICFsMethodId::Exists => Some(fs::exists.into_body()),
        },
        WIPICTableId::Interface7 => {
            if function_id < 64 {
                Some(gen_stub(7, "stub"))
            } else {
                None
            }
        }
        WIPICTableId::Uic => get_uic_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Media => get_media_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Net => get_net_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Interface11 => {
            if function_id < 64 {
                Some(gen_stub(11, "stub"))
            } else {
                None
            }
        }
        WIPICTableId::Interface12 => get_unk12_method_table().into_iter().nth(function_id as usize),
        WIPICTableId::Interface13 => {
            if function_id < 64 {
                Some(gen_stub(13, "stub"))
            } else {
                None
            }
        }
        WIPICTableId::Interface14 => {
            if function_id < 64 {
                Some(gen_stub(14, "stub"))
            } else {
                None
            }
        }
        WIPICTableId::Interface15 => {
            if function_id < 64 {
                Some(gen_stub(15, "stub"))
            } else {
                None
            }
        }
        WIPICTableId::Interface16 => {
            if function_id < 64 {
                Some(gen_stub(16, "stub"))
            } else {
                None
            }
        }
    }
}
