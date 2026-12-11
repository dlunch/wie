use alloc::{format, string::String, vec};
use core::mem::{offset_of, size_of, size_of_val};

use wipi_types::{
    ktf::wipic::{WIPICGraphicsInterface, WIPICKnlInterface},
    wipic::{WIPICError, WIPICFramebuffer},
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

const SVC_CATEGORY: u32 = 1;
const SVC_STDLIB: u32 = 2;

// TApiLinkTable in SKT's ApiLink.h has fourteen basic API groups, libc, then sixty extension pointers.
#[repr(C)]
struct LinkTable {
    kernel: u32,
    basic: [u32; 13],
    stdlib: u32,
    extensions: [u32; 60],
}

const KERNEL: usize = offset_of!(LinkTable, kernel) / size_of::<u32>();
const STDLIB: usize = offset_of!(LinkTable, stdlib) / size_of::<u32>();
const PRINTK: usize = offset_of!(WIPICKnlInterface, printk) / size_of::<u32>();
const SPRINTK: usize = offset_of!(WIPICKnlInterface, sprintk) / size_of::<u32>();

type Method = (usize, usize, fn() -> WIPICMethodBody);

// ApiLink.h uses these standard function offsets on both carriers. The outer table and OEM extensions are carrier-specific.
macro_rules! methods {
    ($layout:ty, $api:ident, $($field:ident / $argc:literal $(=> $body:path)?),* $(,)?) => {
        &[$((offset_of!($layout, $field) / size_of::<u32>(), $argc, || methods!(@body $api::$field $(=> $body)?).into_body())),*]
    };
    (@body $default:path => $override:path) => { $override };
    (@body $default:path) => { $default };
}

struct Api {
    name: &'static str,
    slots: usize,
    methods: &'static [Method],
}

// The SDK's TApiLinkTable starts with pointers to these independently sized function tables.
const CORE_APIS: &[Api] = &[
    Api {
        name: "kernel",
        slots: 109,
        methods: methods!(WIPICKnlInterface, kernel,
            exit / 1, get_cur_program_id / 0,
            create_shared_buf / 2 => shared_buffer::create, destroy_shared_buf / 1 => shared_buffer::destroy,
            get_shared_buf / 1 => shared_buffer::get, alloc / 1, calloc / 1, free / 1,
            get_total_memory / 0, get_free_memory / 0, def_timer / 2, set_timer / 4, unset_timer / 1,
            current_time / 0, get_system_property / 3, get_resource_id / 2, get_resource / 3,
        ),
    },
    Api {
        name: "graphics",
        slots: 80,
        methods: methods!(WIPICGraphicsInterface, graphics,
            get_image_property / 2, get_image_framebuffer / 1, get_screen_framebuffer / 1,
            destroy_offscreen_framebuffer / 1, create_offscreen_framebuffer / 2, init_context / 1,
            set_context / 3, get_context / 3, put_pixel / 4, draw_line / 6, draw_rect / 6, fill_rect / 6,
            copy_frame_buffer / 9, draw_image / 9, copy_area / 8, draw_string / 6, flush_lcd / 6, get_pixel_from_rgb / 3,
            get_rgb_from_pixel / 4, get_display_info / 2, repaint / 5, get_font / 3, get_font_height / 1,
            get_font_ascent / 1, get_font_descent / 1, get_string_width / 3, create_image / 4,
            destroy_image / 1, post_event / 4, set_clone_screen_framebuffer / 2 => set_clone_screen_framebuffer,
        ),
    },
    Api {
        name: "database",
        slots: 13,
        methods: &[],
    },
    Api {
        name: "filesystem",
        slots: 21,
        methods: &[
            (0, 3, || fs::open.into_body()),
            (1, 3, || fs::read.into_body()),
            (2, 3, || fs::write.into_body()),
            (3, 1, || fs::close.into_body()),
            (4, 3, || fs::seek.into_body()),
            (6, 2, || fs::remove.into_body()),
            (15, 2, || fs::exists.into_body()),
            (16, 1, || fs::tell.into_body()),
        ],
    },
    Api {
        name: "misc",
        slots: 9,
        methods: &[(0, 4, || misc::back_light.into_body())],
    },
    Api {
        name: "network",
        slots: 43,
        methods: &[],
    },
    Api {
        name: "util",
        slots: 15,
        methods: &[],
    },
    Api {
        name: "media",
        slots: 64,
        methods: &[
            (0, 3, || media::clip_create.into_body()),
            (1, 1, || media::clip_free.into_body()),
            (3, 3, || media::clip_get_type.into_body()),
            (4, 3, || media::clip_put_data.into_body()),
            (8, 3, || media::clip_get_data.into_body()),
            (10, 1, || media::clip_clear_data.into_body()),
            (11, 2, || media::clip_set_position.into_body()),
            (12, 1, || media::clip_get_volume.into_body()),
            (13, 2, || media::clip_set_volume.into_body()),
            (14, 2, || media::play.into_body()),
            (15, 1, || media::pause.into_body()),
            (16, 1, || media::resume.into_body()),
            (17, 1, || media::stop.into_body()),
            (18, 1, || media::record.into_body()),
            (19, 0, || media::get_volume.into_body()),
            (20, 1, || media::set_volume.into_body()),
            (21, 2, || media::vibrator.into_body()),
            (24, 2, || media::set_mute_state.into_body()),
            (25, 1, || media::get_mute_state.into_body()),
            (26, 4, || media::clip_get_info.into_body()),
        ],
    },
    Api {
        name: "UI",
        slots: 46,
        methods: &[],
    },
    Api {
        name: "serial",
        slots: 6,
        methods: &[],
    },
    Api {
        name: "phone",
        slots: 12,
        methods: &[],
    },
    Api {
        name: "terminal resources",
        slots: 28,
        methods: &[],
    },
    Api {
        name: "IO",
        slots: 10,
        methods: &[],
    },
    Api {
        name: "reserved",
        slots: 1,
        methods: &[],
    },
    Api {
        name: "standard library",
        slots: 33,
        methods: &[],
    },
];

pub fn install(core: &mut ArmCore, system: System, phone_number: String) -> Result<u32> {
    core.register_svc_handler(SVC_CATEGORY, handle_api, &(system, phone_number))?;

    // The remaining root slots hold optional extension tables.
    let mut tables = [0u32; size_of::<LinkTable>() / size_of::<u32>()];
    core.register_svc_handler(SVC_STDLIB, handle_stdlib, &())?;
    for (group, api) in CORE_APIS.iter().enumerate() {
        let mut entries = vec![0u32; api.slots];
        for (slot, entry) in entries.iter_mut().enumerate() {
            *entry = if group == STDLIB {
                core.make_svc_stub(SVC_STDLIB, slot as u32)?
            } else {
                core.make_svc_stub(SVC_CATEGORY, ((group as u32) << 16) | slot as u32)?
            };
        }
        let address = Allocator::alloc(core, size_of_val(entries.as_slice()) as u32)?;
        core.write_bytes(address, bytemuck::cast_slice(&entries))?;
        tables[group] = address;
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
    if group == KERNEL && matches!(slot, PRINTK | SPRINTK) {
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
    match id.0 {
        0 => EmulatedFunction::call(&stdlib::strcpy, core, &mut ()).await?.write(core, lr),
        1 => EmulatedFunction::call(&stdlib::strncpy, core, &mut ()).await?.write(core, lr),
        2 => EmulatedFunction::call(&stdlib::strcat, core, &mut ()).await?.write(core, lr),
        4 => EmulatedFunction::call(&stdlib::strcmp, core, &mut ()).await?.write(core, lr),
        11 => EmulatedFunction::call(&stdlib::strstr, core, &mut ()).await?.write(core, lr),
        12 => EmulatedFunction::call(&stdlib::strlen, core, &mut ()).await?.write(core, lr),
        14 => EmulatedFunction::call(&stdlib::memcpy, core, &mut ()).await?.write(core, lr),
        15 => EmulatedFunction::call(&stdlib::memmove, core, &mut ()).await?.write(core, lr),
        18 => EmulatedFunction::call(&stdlib::memset, core, &mut ()).await?.write(core, lr),
        slot => {
            let registers = [core.read_param(0)?, core.read_param(1)?, core.read_param(2)?, core.read_param(3)?];
            tracing::warn!("stub SKT WIPI-C standard library slot {slot}, r0-r3={registers:#x?}");
            Err(WieError::Unimplemented(format!("SKT WIPI-C standard library slot {slot}")))
        }
    }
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
