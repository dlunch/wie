use core::mem::{size_of, size_of_val};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};
use wie_wipi_c::{
    MethodImpl, WIPICMethodBody,
    api::{fs, graphics, kernel, media, misc, net, util},
};

use crate::runtime::{SVC_CATEGORY_WIPIC, svc_ids::WIPICTableId};

use super::method_table::{gen_unk_stub, net_reserved1, net_reserved2, net_reserved3};

const METHOD_COUNT: u16 = 236;
/// From this index on, a thunk needs a second register to reach the table entry.
const FIRST_TWO_REGISTER_THUNK: u16 = 158;

pub fn write_method_table(core: &mut ArmCore) -> Result<u32> {
    let ptr_table = Allocator::alloc(core, u32::from(METHOD_COUNT) * size_of::<u32>() as u32)?;
    for index in 0..METHOD_COUNT {
        let method = core.make_svc_stub(SVC_CATEGORY_WIPIC, WIPICTableId::Mn.function_id(index))?;
        write_generic(core, ptr_table + u32::from(index) * size_of::<u32>() as u32, method)?;
    }
    Ok(ptr_table)
}

/// The thunks of the image push the leading arguments to free registers for the table lookup.
pub fn restore_thunk_arguments(core: &mut ArmCore, index: u16) -> Result<()> {
    let mut registers = core.save_context();
    if index < FIRST_TWO_REGISTER_THUNK {
        registers.r0 = read_generic(core, registers.sp)?;
        registers.sp += size_of::<u32>() as u32;
    } else {
        let arguments: [u32; 2] = read_generic(core, registers.sp)?;
        [registers.r0, registers.r1] = arguments;
        registers.sp += size_of_val(&arguments) as u32;
    }
    core.restore_context(&registers);
    Ok(())
}

pub fn get_method_body(index: u16) -> WIPICMethodBody {
    match index {
        0 => kernel::printk.into_body(),
        1 => kernel::sprintk.into_body(),
        2 => kernel::execute.into_body(),
        4 => kernel::load.into_body(),
        6 => kernel::exit.into_body(),
        8 => kernel::get_exec_names.into_body(),
        9 => kernel::def_timer.into_body(),
        10 => kernel::set_timer.into_body(),
        11 => kernel::unset_timer.into_body(),
        12 => kernel::create_shared_buf.into_body(),
        13 => kernel::get_shared_buf.into_body(),
        16 => kernel::alloc.into_body(),
        17 => kernel::calloc.into_body(),
        18 => kernel::free.into_body(),
        19 => kernel::get_total_memory.into_body(),
        20 => kernel::get_free_memory.into_body(),
        21 => kernel::get_cur_program_id.into_body(),
        25 => kernel::get_access_level.into_body(),
        26 => kernel::get_program_name.into_body(),
        27 => kernel::current_time.into_body(),
        28 => kernel::get_system_property.into_body(),
        29 => kernel::set_system_property.into_body(),
        30 => kernel::get_resource_id.into_body(),
        31 => kernel::get_resource.into_body(),
        32 => graphics::get_image_property.into_body(),
        33 => graphics::get_image_framebuffer.into_body(),
        34 => graphics::get_screen_framebuffer.into_body(),
        35 => graphics::destroy_offscreen_framebuffer.into_body(),
        36 => graphics::create_offscreen_framebuffer.into_body(),
        37 => graphics::init_context.into_body(),
        38 => graphics::set_context.into_body(),
        39 => graphics::get_context.into_body(),
        40 => graphics::put_pixel.into_body(),
        41 => graphics::draw_line.into_body(),
        42 => graphics::draw_rect.into_body(),
        43 => graphics::fill_rect.into_body(),
        44 => graphics::copy_frame_buffer.into_body(),
        45 => graphics::draw_image.into_body(),
        46 => graphics::copy_area.into_body(),
        47 => graphics::draw_arc.into_body(),
        48 => graphics::fill_arc.into_body(),
        49 => graphics::draw_string.into_body(),
        51 => graphics::get_rgb_pixels.into_body(),
        52 => graphics::set_rgb_pixels.into_body(),
        53 => graphics::flush_lcd.into_body(),
        54 => graphics::get_pixel_from_rgb.into_body(),
        55 => graphics::get_display_info.into_body(),
        56 => graphics::repaint.into_body(),
        57 => graphics::get_font.into_body(),
        58 => graphics::get_font_height.into_body(),
        59 => graphics::get_font_ascent.into_body(),
        60 => graphics::get_font_descent.into_body(),
        61 => graphics::get_string_width.into_body(),
        63 => graphics::create_image.into_body(),
        64 => graphics::destroy_image.into_body(),
        116 => net::connect.into_body(),
        117 => net::close.into_body(),
        118 => net::socket.into_body(),
        120 => net::socket_connect.into_body(),
        121 => net::socket_write.into_body(),
        122 => net::socket_read.into_body(),
        123 => net::socket_send_to.into_body(),
        124 => net::socket_rcv_from.into_body(),
        125 => net::set_write_callback.into_body(),
        126 => net::set_read_callback.into_body(),
        127 => net::socket_close.into_body(),
        129 => net::get_host_addr.into_body(),
        147 => util::htonl.into_body(),
        148 => util::htons.into_body(),
        149 => util::ntohl.into_body(),
        150 => util::ntohs.into_body(),
        151 => util::inet_addr.into_body(),
        152 => util::inet_addr_str.into_body(),
        160 => fs::open.into_body(),
        161 => fs::read.into_body(),
        162 => fs::write.into_body(),
        163 => fs::close.into_body(),
        164 => fs::seek.into_body(),
        165 => fs::file_attribute.into_body(),
        166 => fs::remove.into_body(),
        167 => fs::rename.into_body(),
        168 => fs::make_directory.into_body(),
        169 => fs::remove_directory.into_body(),
        170 => fs::list.into_body(),
        171 => fs::total_space.into_body(),
        172 => fs::available.into_body(),
        173 => media::clip_create.into_body(),
        174 => media::clip_free.into_body(),
        176 => media::clip_get_type.into_body(),
        177 => media::clip_put_data.into_body(),
        180 => media::clip_get_data.into_body(),
        182 => media::clip_clear_data.into_body(),
        183 => media::play.into_body(),
        184 => media::pause.into_body(),
        185 => media::resume.into_body(),
        186 => media::stop.into_body(),
        187 => media::record.into_body(),
        188 => media::get_volume.into_body(),
        189 => media::set_volume.into_body(),
        190 => media::vibrator.into_body(),
        219 => misc::back_light.into_body(),
        224 => net_reserved1.into_body(),
        225 => net_reserved2.into_body(),
        226 => net_reserved3.into_body(),
        228 => media::clip_get_volume.into_body(),
        229 => media::clip_set_volume.into_body(),
        232 => media::get_mute_state.into_body(),
        233 => media::set_mute_state.into_body(),
        _ => gen_unk_stub(WIPICTableId::Mn as u32, index.into()),
    }
}

#[cfg(test)]
mod tests {
    use wie_backend::Options;
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, write_generic};

    use super::restore_thunk_arguments;

    #[test]
    fn restores_the_arguments_that_each_thunk_form_pushed() -> Result<()> {
        let mut core = ArmCore::new(Options::default())?;
        Allocator::init(&mut core)?;
        let stack = Allocator::alloc(&mut core, 12)?;
        write_generic(&mut core, stack, [1u32, 2, 3])?;

        for (index, arguments, pushed_words) in [(157, [1, 20], 1), (158, [1, 2], 2)] {
            let mut registers = core.save_context();
            registers.r0 = 10;
            registers.r1 = 20;
            registers.sp = stack;
            core.restore_context(&registers);

            restore_thunk_arguments(&mut core, index)?;

            let registers = core.save_context();
            assert_eq!([registers.r0, registers.r1], arguments);
            assert_eq!(registers.sp, stack + pushed_words * 4);
        }

        Ok(())
    }
}
