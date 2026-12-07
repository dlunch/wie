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
    tracing::debug!("ITextCtl.AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITextCtl.Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        let ctl: TextCtl = read_generic(core, this)?;
        helpers::free(core, ctx.shell, ctl.text)?;
        Allocator::free(core, this, size_of::<TextCtl>() as u32)?;
    }
    Ok(refs)
}

async fn handle_event(core: &mut ArmCore, ctx: &mut Context, this: u32, event: u32, key: u32, data: u32) -> Result<u32> {
    tracing::debug!("ITextCtl.HandleEvent({this:#x}, {event:#x}, {key:#x}, {data:#x})");
    let mut ctl: TextCtl = read_generic(core, this)?;
    if ctl.active == 0 || event != EVT_KEY || !(AVK_0..=AVK_POUND).contains(&key) {
        return Ok(0);
    }
    let previous = helpers::wide_string(core, ctl.text)?;
    if let Some(input) = ctx.system.platform().text_input(&previous).await {
        let mut text = helpers::encode_wide(&input);
        text.truncate(ctl.max_chars as usize);
        text.push(0);
        let bytes = cast_slice(&text);
        let ptr = helpers::malloc(core, ctx.shell, bytes.len() as u32)?;
        if ptr == 0 {
            return Ok(0);
        }
        core.write_bytes(ptr, bytes)?;
        helpers::free(core, ctx.shell, ctl.text)?;
        ctl.text = ptr;
        write_generic(core, this, ctl)?;
    }
    Ok(1)
}

async fn redraw(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITextCtl.Redraw({this:#x})");
    let state: Shell = read_generic(core, ctx.shell)?;
    let ctl: TextCtl = read_generic(core, this)?;
    let text = helpers::wide_string(core, ctl.text)?;
    display::control_text(core, &ctx.system, state.display, ctl.rect, &text)?;
    Ok(1)
}

async fn set_active(core: &mut ArmCore, _: &mut Context, this: u32, active: u32) -> Result<()> {
    tracing::debug!("ITextCtl.SetActive({this:#x}, {active:#x})");
    let mut ctl: TextCtl = read_generic(core, this)?;
    ctl.active = u32::from(active != 0);
    write_generic(core, this, ctl)
}

async fn is_active(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITextCtl.IsActive({this:#x})");
    Ok(read_generic::<TextCtl, _>(core, this)?.active)
}

async fn set_rect(core: &mut ArmCore, _: &mut Context, this: u32, rect: u32) -> Result<()> {
    tracing::debug!("ITextCtl.SetRect({this:#x}, {rect:#x})");
    let mut ctl: TextCtl = read_generic(core, this)?;
    ctl.rect = read_generic(core, rect)?;
    write_generic(core, this, ctl)
}

stub!(get_rect, "ITextCtl.GetRect", (this, rect));

stub!(set_properties, "ITextCtl.SetProperties", (this, properties));

stub!(get_properties, "ITextCtl.GetProperties", (this), 0);

stub!(reset, "ITextCtl.Reset", (this));

stub!(set_title, "ITextCtl.SetTitle", (this, resource, id, title), 0);

stub!(set_text, "ITextCtl.SetText", (this, text, len), 0);

stub!(get_text, "ITextCtl.GetText", (this, buffer, len), 0);

async fn get_text_ptr(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITextCtl.GetTextPtr({this:#x})");
    Ok(read_generic::<TextCtl, _>(core, this)?.text)
}

stub!(enable_command, "ITextCtl.EnableCommand", (this, enable, command));

async fn set_max_size(core: &mut ArmCore, _: &mut Context, this: u32, max_chars: u32) -> Result<()> {
    tracing::debug!("ITextCtl.SetMaxSize({this:#x}, {max_chars:#x})");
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

stub!(set_soft_key_menu, "ITextCtl.SetSoftKeyMenu", (this, menu));

async fn set_input_mode(core: &mut ArmCore, _: &mut Context, this: u32, mode: u32) -> Result<u32> {
    tracing::debug!("ITextCtl.SetInputMode({this:#x}, {mode:#x})");
    let mut ctl: TextCtl = read_generic(core, this)?;
    if mode != AEE_TM_CURRENT {
        ctl.mode = mode;
        write_generic(core, this, ctl)?;
    }
    Ok(ctl.mode)
}
