mod table;

use alloc::{format, string::String, vec};
use core::mem::{offset_of, size_of, size_of_val};

use wipi_types::{
    ktf::wipic::{WIPICGraphicsInterface, WIPICKnlInterface},
    wipic::{TargetPtr, WIPICError, WIPICFramebuffer},
};

use wie_backend::System;
use wie_core_arm::{Allocator, ArmCore, EmulatedFunction, ResultWriter, SvcId, stdlib};
use wie_util::{
    ByteWrite, Result, WieError, read_generic, read_null_terminated_string_bytes, sprintf, write_generic, write_null_terminated_string_bytes,
};
use wie_wipi_c::{
    MethodImpl, WIPICContext, WIPICMethodBody, WIPICMethodResult,
    api::{fs, graphics, kernel, media, misc},
};

use super::{
    context::{CLONE_FRAMEBUFFER, SktContext},
    shared_buffer,
};

use self::table::{
    DatabaseTable, FilesystemTable, GraphicsTable, IoTable, KernelTable, LinkTable, MediaTable, MiscTable, NetworkTable, PhoneTable, ReservedTable,
    SerialTable, StdlibTable, TerminalResourcesTable, UiTable, UtilTable,
};

const SVC_CATEGORY: u32 = 1;
const SVC_STDLIB: u32 = 2;

macro_rules! slot {
    ($layout:ty, $($field:ident).+) => { offset_of!($layout, $($field).+) / size_of::<TargetPtr>() };
}

const KERNEL: usize = slot!(LinkTable, kernel);
const STDLIB: usize = slot!(LinkTable, stdlib);
const PRINTK: usize = slot!(KernelTable, common.printk);
const SPRINTK: usize = slot!(KernelTable, common.sprintk);

type Method = (usize, usize, fn() -> WIPICMethodBody);

macro_rules! methods {
    ($layout:ty, $api:ident, $($field:ident / $argc:literal $(=> $body:path)?),* $(,)?) => {
        &[$((slot!($layout, $field), $argc, || methods!(@body $api::$field $(=> $body)?).into_body())),*]
    };
    (@body $default:path => $override:path) => { $override };
    (@body $default:path) => { $default };
}

struct Api {
    root_slot: usize,
    name: &'static str,
    slots: usize,
    methods: &'static [Method],
}

macro_rules! api {
    ($field:ident, $layout:ty, $name:literal, $methods:expr) => {
        Api {
            root_slot: slot!(LinkTable, $field),
            slots: size_of::<$layout>() / size_of::<TargetPtr>(),
            name: $name,
            methods: $methods,
        }
    };
}

const CORE_APIS: &[Api] = &[
    api!(
        kernel,
        KernelTable,
        "kernel",
        methods!(WIPICKnlInterface, kernel,
            exit / 1, get_cur_program_id / 0,
            create_shared_buf / 2 => shared_buffer::create, destroy_shared_buf / 1 => shared_buffer::destroy,
            get_shared_buf / 1 => shared_buffer::get, alloc / 1, calloc / 1, free / 1,
            get_total_memory / 0, get_free_memory / 0, def_timer / 2, set_timer / 4, unset_timer / 1,
            current_time / 0, get_system_property / 3, get_resource_id / 2, get_resource / 3,
            reserved5 / 2 => reserved5, get_platform_version / 2 => get_platform_version,
        )
    ),
    api!(
        graphics,
        GraphicsTable,
        "graphics",
        methods!(WIPICGraphicsInterface, graphics,
            get_image_property / 2, get_image_framebuffer / 1, get_screen_framebuffer / 1,
            destroy_offscreen_framebuffer / 1, create_offscreen_framebuffer / 2, init_context / 1,
            set_context / 3, get_context / 3, put_pixel / 4, draw_line / 6, draw_rect / 6, fill_rect / 6,
            copy_frame_buffer / 9, draw_image / 9, copy_area / 8, draw_string / 6, flush_lcd / 6, get_pixel_from_rgb / 3,
            get_rgb_from_pixel / 4, get_display_info / 2, repaint / 5, get_font / 3, get_font_height / 1,
            get_font_ascent / 1, get_font_descent / 1, get_string_width / 3, create_image / 4,
            destroy_image / 1, post_event / 4, set_clone_screen_framebuffer / 2 => set_clone_screen_framebuffer,
        )
    ),
    api!(database, DatabaseTable, "database", &[]),
    api!(
        filesystem,
        FilesystemTable,
        "filesystem",
        methods!(FilesystemTable, fs,
            open / 3, read / 3, write / 3, close / 1, seek / 3, remove / 2, is_exist / 2 => fs::exists, tell / 1,
        )
    ),
    api!(misc, MiscTable, "misc", methods!(MiscTable, misc, back_light / 4)),
    api!(network, NetworkTable, "network", &[]),
    api!(util, UtilTable, "util", &[]),
    api!(
        media,
        MediaTable,
        "media",
        methods!(
            MediaTable,
            media,
            clip_create / 3,
            clip_free / 1,
            clip_get_type / 3,
            clip_put_data / 3,
            clip_get_data / 3,
            clip_clear_data / 1,
            clip_set_position / 2,
            clip_get_volume / 1,
            clip_set_volume / 2,
            play / 2,
            pause / 1,
            resume / 1,
            stop / 1,
            record / 1,
            get_volume / 0,
            set_volume / 1,
            vibrator / 2,
            set_mute_state / 2,
            get_mute_state / 1,
            clip_get_info / 4,
        )
    ),
    api!(ui, UiTable, "UI", &[]),
    api!(serial, SerialTable, "serial", &[]),
    api!(phone, PhoneTable, "phone", &[]),
    api!(terminal_resources, TerminalResourcesTable, "terminal resources", &[]),
    api!(io, IoTable, "IO", &[]),
    api!(reserved54, ReservedTable, "reserved", &[]),
    api!(stdlib, StdlibTable, "standard library", &[]),
];

pub fn install(core: &mut ArmCore, system: System, phone_number: String) -> Result<u32> {
    core.register_svc_handler(SVC_CATEGORY, handle_api, &(system, phone_number))?;

    // The remaining root slots hold optional extension tables.
    let mut tables = [0u32; size_of::<LinkTable>() / size_of::<TargetPtr>()];
    core.register_svc_handler(SVC_STDLIB, handle_stdlib, &())?;
    for (group, api) in CORE_APIS.iter().enumerate() {
        let mut entries = vec![0u32; api.slots];
        for (slot, entry) in entries.iter_mut().enumerate() {
            *entry = if api.root_slot == STDLIB {
                core.make_svc_stub(SVC_STDLIB, slot as u32)?
            } else {
                core.make_svc_stub(SVC_CATEGORY, ((group as u32) << 16) | slot as u32)?
            };
        }
        let address = Allocator::alloc(core, size_of_val(entries.as_slice()) as u32)?;
        core.write_bytes(address, bytemuck::cast_slice(&entries))?;
        tables[api.root_slot] = address;
    }
    let address = Allocator::alloc(core, size_of_val(&tables) as u32)?;
    core.write_bytes(address, bytemuck::cast_slice(&tables))?;
    Ok(address)
}

async fn handle_api(core: &mut ArmCore, state: &mut (System, String), id: SvcId) -> Result<()> {
    let (_, lr) = core.read_pc_lr()?;
    let group = (id.0 >> 16) as usize;
    let api = CORE_APIS
        .get(group)
        .ok_or_else(|| WieError::Unimplemented(format!("SKT WIPI-C table {group}")))?;
    let slot = id.0 as u16 as usize;
    if api.root_slot == KERNEL && matches!(slot, PRINTK | SPRINTK) {
        // A variadic call can reach the guest stack after R0–R3. Read only arguments requested by the format.
        let format_index = usize::from(slot == SPRINTK);
        let ptr_format = core.read_param(format_index)?;
        let destination = if slot == SPRINTK {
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
            state.0.platform().write_stdout(encoding_rs::EUC_KR.decode(&output).0.as_bytes());
        }
        return (output.len() as u32).write(core, lr);
    }
    let Some(&(_, count, method)) = api.methods.iter().find(|&&(index, _, _)| index == slot) else {
        let registers = [core.read_param(0)?, core.read_param(1)?, core.read_param(2)?, core.read_param(3)?];
        tracing::warn!("stub SKT WIPI-C {} slot {slot}, r0-r3={registers:#x?}", api.name);
        return Err(WieError::Unimplemented(format!("SKT WIPI-C {} slot {slot}", api.name)));
    };
    let mut args = [0; 9];
    for (index, arg) in args[..count].iter_mut().enumerate() {
        *arg = core.read_param(index)?;
    }
    let mut context = SktContext {
        core: core.clone(),
        system: state.0.clone(),
        phone_number: state.1.clone(),
    };
    let result = method().call(&mut context, &args[..count]).await?;
    core.write_return_value(&result.results)?;
    core.set_next_pc(lr)
}

async fn handle_stdlib(core: &mut ArmCore, _: &mut (), id: SvcId) -> Result<()> {
    let (_, lr) = core.read_pc_lr()?;
    match id.0 as usize {
        slot if slot == slot!(StdlibTable, strcpy) => EmulatedFunction::call(&stdlib::strcpy, core, &mut ()).await?.write(core, lr),
        slot if slot == slot!(StdlibTable, strncpy) => EmulatedFunction::call(&stdlib::strncpy, core, &mut ()).await?.write(core, lr),
        slot if slot == slot!(StdlibTable, strcat) => EmulatedFunction::call(&stdlib::strcat, core, &mut ()).await?.write(core, lr),
        slot if slot == slot!(StdlibTable, strcmp) => EmulatedFunction::call(&stdlib::strcmp, core, &mut ()).await?.write(core, lr),
        slot if slot == slot!(StdlibTable, strstr) => EmulatedFunction::call(&stdlib::strstr, core, &mut ()).await?.write(core, lr),
        slot if slot == slot!(StdlibTable, strlen) => EmulatedFunction::call(&stdlib::strlen, core, &mut ()).await?.write(core, lr),
        slot if slot == slot!(StdlibTable, memcpy) => EmulatedFunction::call(&stdlib::memcpy, core, &mut ()).await?.write(core, lr),
        slot if slot == slot!(StdlibTable, memmove) => EmulatedFunction::call(&stdlib::memmove, core, &mut ()).await?.write(core, lr),
        slot if slot == slot!(StdlibTable, memset) => EmulatedFunction::call(&stdlib::memset, core, &mut ()).await?.write(core, lr),
        slot => {
            let registers = [core.read_param(0)?, core.read_param(1)?, core.read_param(2)?, core.read_param(3)?];
            tracing::warn!("stub SKT WIPI-C standard library slot {slot}, r0-r3={registers:#x?}");
            Err(WieError::Unimplemented(format!("SKT WIPI-C standard library slot {slot}")))
        }
    }
}

// ApiLink.h reserves this slot. The observed caller passes an orientation string and zero, then discards R0.
async fn reserved5(_context: &mut dyn WIPICContext, command: u32, argument: u32) -> Result<i32> {
    tracing::warn!("stub MC_knlReserved5({command:#x}, {argument:#x})");
    Ok(0)
}

async fn get_platform_version(context: &mut dyn WIPICContext, output: u32, size: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("OEMC_knlGetPlatformVersion({output:#x}, {size})");
    const VERSION: &[u8] = b"2.0.0\0";
    if output == 0 {
        return Err(WIPICError::Invalid.into());
    }
    if size < VERSION.len() as i32 {
        return Err(WIPICError::InsufficientBufferSize.into());
    }
    context.write_bytes(output, VERSION)?;
    Ok(0)
}

async fn set_clone_screen_framebuffer(context: &mut dyn WIPICContext, screen: u32, output: u32) -> WIPICMethodResult<i32> {
    tracing::debug!("OEMC_grpSetCloneScreenFrameBuffer({screen}, {output:#x})");
    if screen != 0 || output == 0 {
        return Err(WIPICError::Invalid.into());
    }
    let mut clone = read_generic::<u32, _>(context, CLONE_FRAMEBUFFER)?;
    if clone == 0 {
        let source = graphics::get_screen_framebuffer(context, screen).await?;
        let record: WIPICFramebuffer = read_generic(context, context.data_ptr(source)?)?;
        let image = graphics::FrameBuffer(record).image(context)?;
        let result = graphics::FrameBuffer::from_image(context, &*image).and_then(|framebuffer| framebuffer.into_handle(context));
        clone = match result {
            Ok(handle) => handle.0,
            Err(WieError::AllocationFailure) => return Err(WIPICError::NoMemory.into()),
            Err(error) => return Err(error.into()),
        };
        write_generic(context, CLONE_FRAMEBUFFER, clone)?;
    }
    write_generic(context, output, clone)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, NextTick, Options};

    use super::*;

    #[test]
    fn platform_version_checks_the_callers_buffer() -> Result<()> {
        let system = System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner);
        let mut core = ArmCore::new(Options::default())?;
        Allocator::init(&mut core)?;
        let root = install(&mut core, system.clone(), String::new())?;
        let kernel: u32 = read_generic(&core, root + offset_of!(LinkTable, kernel) as u32)?;
        let query: u32 = read_generic(&core, kernel + offset_of!(KernelTable, common.get_platform_version) as u32)?;
        let output = Allocator::alloc(&mut core, 7)?;
        core.write_bytes(output, &[0xff; 7])?;

        let mut cpu = core.clone();
        let task = core.run_in_thread(move || async move {
            for (ptr, size, error) in [(0, 6, WIPICError::Invalid), (output, 5, WIPICError::InsufficientBufferSize)] {
                assert_eq!(cpu.run_function::<u32>(query, &[ptr, size]).await?, error as u32);
            }
            assert_eq!(read_generic::<[u8; 7], _>(&cpu, output)?, [0xff; 7]);
            assert_eq!(cpu.run_function::<u32>(query, &[output, 6]).await?, 0);
            Ok(())
        })?;
        system.spawn(move || task);
        while matches!(system.tick()?, NextTick::Ready) {}
        assert_eq!(&read_generic::<[u8; 7], _>(&core, output)?, b"2.0.0\0\xff");
        Ok(())
    }
}
