use alloc::vec::Vec;
use core::mem::size_of;

use bytemuck::{Pod, Zeroable, cast_slice};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteWrite, Result, WieError, read_generic, write_generic};

use crate::{
    Context, Method, Object, allocate, display, helpers,
    sdk::{AVK_0, AVK_POUND, EVT_KEY},
    shell::Shell,
};

const AEE_TM_CURRENT: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TextCtl {
    object: Object,
    rect: [i16; 4],
    text: u32,
    active: u32,
    mode: u32,
    max_chars: u32,
}

pub fn new(core: &mut ArmCore, vt: u32, shell: u32) -> Result<u32> {
    let text = helpers::malloc(core, shell, size_of::<u16>() as u32)?;
    if text == 0 {
        return Err(WieError::AllocationFailure);
    }
    allocate(
        core,
        TextCtl {
            object: Object { vt, refs: 1 },
            text,
            max_chars: u16::MAX.into(),
            ..TextCtl::zeroed()
        },
    )
}

fn replace_text(core: &mut ArmCore, shell: u32, this: u32, mut text: Vec<u16>) -> Result<u32> {
    let mut ctl: TextCtl = read_generic(core, this)?;
    text.truncate(ctl.max_chars as usize);
    text.push(0);
    let bytes = cast_slice(&text);
    let ptr = helpers::malloc(core, shell, bytes.len() as u32)?;
    if ptr == 0 {
        return Ok(0);
    }
    core.write_bytes(ptr, bytes)?;
    helpers::free(core, shell, ctl.text)?;
    ctl.text = ptr;
    write_generic(core, this, ctl)?;
    Ok(1)
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    handle_event,
    redraw,
    set_active,
    is_active,
    set_rect,
    get_rect,
    set_properties,
    get_properties,
    reset,
    set_title,
    set_text,
    get_text,
    get_text_ptr,
    enable_command,
    set_max_size,
    set_soft_key_menu,
    set_input_mode,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITEXTCTL_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITEXTCTL_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        let ctl: TextCtl = read_generic(core, this)?;
        helpers::free(core, ctx.shell, ctl.text)?;
        Allocator::free(core, this, size_of::<TextCtl>() as u32)?;
    }
    Ok(refs)
}

async fn handle_event(core: &mut ArmCore, ctx: &mut Context, this: u32, event: u32, key: u32, data: u32) -> Result<u32> {
    tracing::debug!("ITEXTCTL_HandleEvent({this:#x}, {event:#x}, {key:#x}, {data:#x})");
    let ctl: TextCtl = read_generic(core, this)?;
    if ctl.active == 0 || event != EVT_KEY || !(AVK_0..=AVK_POUND).contains(&key) {
        return Ok(0);
    }
    let previous = helpers::wide_string(core, ctl.text)?;
    let Some(input) = ctx.system.platform().text_input(&previous).await else {
        return Ok(1);
    };
    replace_text(core, ctx.shell, this, helpers::encode_wide(&input))
}

async fn redraw(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITEXTCTL_Redraw({this:#x})");
    let state: Shell = read_generic(core, ctx.shell)?;
    let ctl: TextCtl = read_generic(core, this)?;
    let text = helpers::wide_string(core, ctl.text)?;
    display::control_text(core, &ctx.system, state.display, ctl.rect, &text)?;
    Ok(1)
}

async fn set_active(core: &mut ArmCore, _: &mut Context, this: u32, active: u32) -> Result<()> {
    tracing::debug!("ITEXTCTL_SetActive({this:#x}, {active:#x})");
    let mut ctl: TextCtl = read_generic(core, this)?;
    ctl.active = u32::from(active != 0);
    write_generic(core, this, ctl)
}

async fn is_active(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITEXTCTL_IsActive({this:#x})");
    Ok(read_generic::<TextCtl, _>(core, this)?.active)
}

async fn set_rect(core: &mut ArmCore, _: &mut Context, this: u32, rect: u32) -> Result<()> {
    tracing::debug!("ITEXTCTL_SetRect({this:#x}, {rect:#x})");
    let mut ctl: TextCtl = read_generic(core, this)?;
    ctl.rect = read_generic(core, rect)?;
    write_generic(core, this, ctl)
}

stub!(get_rect, "ITEXTCTL_GetRect", (this, rect));

stub!(set_properties, "ITEXTCTL_SetProperties", (this, properties));

stub!(get_properties, "ITEXTCTL_GetProperties", (this), 0);

async fn reset(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<()> {
    tracing::debug!("ITEXTCTL_Reset({this:#x})");
    let mut ctl: TextCtl = read_generic(core, this)?;
    ctl.active = 0;
    write_generic(core, ctl.text, 0u16)?;
    write_generic(core, this, ctl)
}

stub!(set_title, "ITEXTCTL_SetTitle", (this, resource, id, title), 0);

async fn set_text(core: &mut ArmCore, ctx: &mut Context, this: u32, text: u32, length: u32) -> Result<u32> {
    tracing::debug!("ITEXTCTL_SetText({this:#x}, {text:#x}, {length:#x})");
    let mut units = Vec::new();
    // A negative length selects the whole string; as an unsigned value it exceeds every string.
    while (units.len() as u32) < length {
        let unit: u16 = read_generic(core, text + (units.len() * size_of::<u16>()) as u32)?;
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    replace_text(core, ctx.shell, this, units)
}

async fn get_text(core: &mut ArmCore, _: &mut Context, this: u32, buffer: u32, max_chars: u32) -> Result<u32> {
    tracing::debug!("ITEXTCTL_GetText({this:#x}, {buffer:#x}, {max_chars:#x})");
    if max_chars == 0 {
        return Ok(0);
    }
    let ctl: TextCtl = read_generic(core, this)?;
    // The limit includes the terminator.
    let size = helpers::wide_length(core, ctl.text)?.min(max_chars - 1) * size_of::<u16>() as u32;
    core.copy_bytes(buffer, ctl.text, size)?;
    write_generic(core, buffer + size, 0u16)?;
    Ok(1)
}

async fn get_text_ptr(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITEXTCTL_GetTextPtr({this:#x})");
    Ok(read_generic::<TextCtl, _>(core, this)?.text)
}

stub!(enable_command, "ITEXTCTL_EnableCommand", (this, enable, command));

async fn set_max_size(core: &mut ArmCore, _: &mut Context, this: u32, max_chars: u32) -> Result<()> {
    tracing::debug!("ITEXTCTL_SetMaxSize({this:#x}, {max_chars:#x})");
    if max_chars == 0 {
        return Ok(());
    }
    let mut ctl: TextCtl = read_generic(core, this)?;
    ctl.max_chars = max_chars;
    if helpers::wide_length(core, ctl.text)? > max_chars {
        write_generic(core, ctl.text + size_of::<u16>() as u32 * max_chars, 0u16)?;
    }
    write_generic(core, this, ctl)
}

stub!(set_soft_key_menu, "ITEXTCTL_SetSoftKeyMenu", (this, menu));

async fn set_input_mode(core: &mut ArmCore, _: &mut Context, this: u32, mode: u32) -> Result<u32> {
    tracing::debug!("ITEXTCTL_SetInputMode({this:#x}, {mode:#x})");
    let mut ctl: TextCtl = read_generic(core, this)?;
    if mode != AEE_TM_CURRENT {
        ctl.mode = mode;
        write_generic(core, this, ctl)?;
    }
    Ok(ctl.mode)
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use bytemuck::Zeroable;

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, read_generic, write_generic};

    use crate::{Context, allocate, shell::Shell};

    use super::{get_text, new, set_max_size, set_text};

    #[futures_test::test]
    async fn text_length_limits() -> Result<()> {
        let mut core = ArmCore::new(Default::default())?;
        Allocator::init(&mut core)?;
        let shell = allocate(&mut core, Shell::zeroed())?;
        let system = System::new(Box::new(TestPlatform::new()), "test-pid", "test-aid", DefaultTaskRunner);
        let mut ctx = Context { system, shell };
        let ctl = new(&mut core, 0, shell)?;
        let text = Allocator::alloc(&mut core, 12)?;
        let buffer = Allocator::alloc(&mut core, 12)?;
        write_generic(&mut core, text, [1u16, 2, 3, 4, 5, 0])?;
        set_max_size(&mut core, &mut ctx, ctl, 4).await?;
        for (length, max_chars, expected) in [(-1i32, 6, [1u16, 2, 3, 4, 0, 9]), (9, 3, [1, 2, 0, 9, 9, 9]), (2, 6, [1, 2, 0, 9, 9, 9])] {
            write_generic(&mut core, buffer, [9u16; 6])?;
            assert_eq!(set_text(&mut core, &mut ctx, ctl, text, length as u32).await?, 1);
            assert_eq!(get_text(&mut core, &mut ctx, ctl, buffer, max_chars).await?, 1);
            assert_eq!(read_generic::<[u16; 6], _>(&core, buffer)?, expected);
        }
        Ok(())
    }
}
