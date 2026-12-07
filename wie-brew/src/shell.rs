use alloc::{vec, vec::Vec};
use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};

use wie_backend::System;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteWrite, Result, read_generic, read_null_terminated_string_bytes, write_generic};

use crate::{
    AppletVtable, BILL, Context, FILE, FILEMGR, GRAPHICS, HEAP, IMAGE, KTF_SYSTEM, Method, NET, Object, PLAYER, SOCKET, SOUND, TAPI, TEXT, allocate,
    archive::{AppletInfo, ResourceFile},
    billing, file, file_mgr, graphics, heap, helpers, image, invoke, net_mgr,
    sdk::{
        AEECLSID_DISPLAY, AEECLSID_EB_KTF_COM, AEECLSID_EB_KTF_SYSTEM, AEECLSID_FILEMGR, AEECLSID_GRAPHICS, AEECLSID_HEAP, AEECLSID_NET,
        AEECLSID_SOUND, AEECLSID_SOUNDPLAYER, AEECLSID_TAPI, AEECLSID_TEXTCTL, AVK_CLR, AVK_END, ECLASSNOTSUPPORT, EINVALIDTIME, SUCCESS,
    },
    sound, sound_player, tapi, text_ctl,
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Shell {
    pub base: Object,
    pub boot_ms: u64,
    pub random_state: u32,
    pub phone: [u8; 16],
    pub class_id: u32,
    pub info: AppletInfo,
    pub allocated_bytes: u32,
    pub display: u32,
    pub module: u32,
    pub applet: u32,
    pub closing: u32,
    pub timers: u32,
    pub tables: [u32; 17],
    pub dns: net_mgr::DnsThunks,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Timer {
    pub deadline: u64,
    pub next: u32,
    pub callback: u32,
    pub argc: u32,
    pub owner: u32,
    pub args: [u32; 4],
}

pub fn schedule(core: &mut ArmCore, system: &System, shell: u32, owner: u32, delay: u32, callback: u32, args: &[u32]) -> Result<()> {
    let deadline = system.platform().now().raw() + u64::from(delay);
    let mut link = shell + offset_of!(Shell, timers) as u32;
    let next = loop {
        let ptr: u32 = read_generic(core, link)?;
        if ptr == 0 {
            break ptr;
        }
        let timer: Timer = read_generic(core, ptr)?;
        if timer.deadline > deadline {
            break ptr;
        }
        link = ptr + offset_of!(Timer, next) as u32;
    };
    let ptr = Allocator::alloc(core, size_of::<Timer>() as u32)?;
    let mut timer = Timer {
        deadline,
        next,
        callback,
        owner,
        argc: args.len() as u32,
        ..Timer::zeroed()
    };
    timer.args[..args.len()].copy_from_slice(args);
    write_generic(core, ptr, timer)?;
    write_generic(core, link, ptr)
}

pub fn cancel_owner(core: &mut ArmCore, shell: u32, owner: u32) -> Result<()> {
    remove_timers(core, shell, |timer| timer.owner == owner)
}

fn remove_timers(core: &mut ArmCore, shell: u32, matches: impl Fn(&Timer) -> bool) -> Result<()> {
    let mut link = shell + offset_of!(Shell, timers) as u32;
    loop {
        let ptr: u32 = read_generic(core, link)?;
        if ptr == 0 {
            return Ok(());
        }
        let timer: Timer = read_generic(core, ptr)?;
        if matches(&timer) {
            write_generic(core, link, timer.next)?;
            Allocator::free(core, ptr, size_of::<Timer>() as u32)?;
        } else {
            link = ptr + offset_of!(Timer, next) as u32;
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DeviceInfo {
    width: u16,
    height: u16,
    alt_width: u16,
    alt_height: u16,
    scrollbar: u16,
    encoding: u16,
    scroll_delay: u16,
    depth: u16,
    reserved: u32,
    image_delay: u32,
    ram: u32,
    flags: u32,
    prompt: u32,
    close_key: u16,
    close_all: u16,
    language: u32,
    size: u16,
    padding: u16,
    net_linger: u32,
    sleep_defer: u32,
    max_path: u16,
    padding2: u16,
    platform_id: u32,
}

type Constructor = fn(&mut ArmCore, &Shell, u32) -> Result<u32>;
const CLASSES: &[(u32, Constructor)] = &[
    (AEECLSID_DISPLAY, |core, state, _| {
        Object::retain(core, state.display)?;
        Ok(state.display)
    }),
    (AEECLSID_HEAP, |core, state, _| heap::new(core, state.tables[HEAP as usize])),
    (AEECLSID_FILEMGR, |core, state, _| {
        file_mgr::new(core, state.tables[FILEMGR as usize], state.tables[FILE as usize])
    }),
    (AEECLSID_SOUND, |core, state, _| sound::new(core, state.tables[SOUND as usize])),
    (AEECLSID_SOUNDPLAYER, |core, state, _| {
        sound_player::new(core, state.tables[PLAYER as usize])
    }),
    (AEECLSID_NET, |core, state, _| {
        net_mgr::new(core, state.tables[NET as usize], state.tables[SOCKET as usize])
    }),
    (AEECLSID_EB_KTF_COM, |core, state, _| billing::new(core, state.tables[BILL as usize])),
    (AEECLSID_EB_KTF_SYSTEM, |core, state, _| {
        allocate(
            core,
            Object {
                vt: state.tables[KTF_SYSTEM as usize],
                refs: 1,
            },
        )
    }),
    (AEECLSID_GRAPHICS, |core, state, _| graphics::new(core, state.tables[GRAPHICS as usize])),
    (AEECLSID_TEXTCTL, |core, state, shell| {
        text_ctl::new(core, state.tables[TEXT as usize], shell)
    }),
    (AEECLSID_TAPI, |core, state, _| tapi::new(core, state.tables[TAPI as usize])),
];

const EVTFLG_ASYNC: u32 = 2;
const EVTFLG_UNIQUE: u32 = 1;
const AEE_ENC_KSC5601: u16 = 0xfe;
const FLIP: u32 = 1 << 1;
const VIBRATOR: u32 = 1 << 2;
const EXT_SPEAKER: u32 = 1 << 3;
const MIDI: u32 = 1 << 6;
const LNG_KOREAN: u32 = u32::from_le_bytes(*b"ko  ");

async fn resource_file(core: &ArmCore, ctx: &Context, name: u32) -> Result<Option<Vec<u8>>> {
    let name = file::path(&read_null_terminated_string_bytes(core, name)?);
    let fs = ctx.system.filesystem();
    let Some(len) = fs.size(&name).await? else { return Ok(None) };
    let mut bytes = vec![0; len];
    fs.read(&name, 0, len, &mut bytes).await?;
    Ok(Some(bytes))
}

fn copy_resource(core: &mut ArmCore, shell: u32, data: &[u8], buffer: u32) -> Result<u32> {
    let ptr = if buffer == 0 {
        helpers::malloc(core, shell, data.len() as u32)?
    } else {
        buffer
    };
    if ptr != 0 {
        core.write_bytes(ptr, data)?;
    }
    Ok(ptr)
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    create_instance,
    query_class,
    get_device_info,
    start_applet,
    close_applet,
    can_start_applet,
    active_applet,
    enum_applet_init,
    enum_next_applet,
    set_timer,
    cancel_timer,
    get_timer_expiration,
    create_dialog,
    get_active_dialog,
    end_dialog,
    load_res_string,
    load_res_data,
    load_res_object,
    free_res_data,
    send_event,
    beep,
    get_prefs,
    set_prefs,
    get_item_style,
    prompt,
    message_box,
    message_box_text,
    set_alarm,
    cancel_alarm,
    alarms_active,
    get_handler,
    register_handler,
    register_notify,
    notify,
    resume,
    force_exit,
    get_position,
    check_priv_level,
    is_valid_resource,
    load_res_data_ex,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IShell.AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IShell.Release({this:#x})");
    Object::release(core, this)
}

async fn create_instance(core: &mut ArmCore, _: &mut Context, this: u32, class_id: u32, out: u32) -> Result<u32> {
    tracing::debug!("IShell.CreateInstance({this:#x}, {class_id:#x}, {out:#x})");
    let Some((_, constructor)) = CLASSES.iter().find(|(cls, _)| *cls == class_id) else {
        tracing::warn!("stub IShell.CreateInstance({this:#x}, {class_id:#x}, {out:#x})");
        write_generic(core, out, 0u32)?;
        return Ok(ECLASSNOTSUPPORT);
    };
    let state: Shell = read_generic(core, this)?;
    let object = constructor(core, &state, this)?;
    write_generic(core, out, object)?;
    Ok(SUCCESS)
}

async fn query_class(core: &mut ArmCore, _: &mut Context, this: u32, class_id: u32, info: u32) -> Result<u32> {
    tracing::debug!("IShell.QueryClass({this:#x}, {class_id:#x}, {info:#x})");
    let state: Shell = read_generic(core, this)?;
    if class_id == state.class_id {
        if info != 0 {
            write_generic(core, info, state.info)?;
        }
        return Ok(1);
    }
    Ok(u32::from(info == 0 && CLASSES.iter().any(|(cls, _)| *cls == class_id)))
}

async fn get_device_info(core: &mut ArmCore, ctx: &mut Context, this: u32, info: u32) -> Result<()> {
    tracing::debug!("IShell.GetDeviceInfo({this:#x}, {info:#x})");
    let screen = ctx.system.platform().screen();
    let size: u16 = read_generic(core, info + offset_of!(DeviceInfo, size) as u32)?;
    let device = DeviceInfo {
        width: screen.width() as u16,
        height: screen.height() as u16,
        encoding: AEE_ENC_KSC5601,
        depth: 16,
        flags: FLIP | VIBRATOR | EXT_SPEAKER | MIDI,
        language: LNG_KOREAN,
        close_key: AVK_CLR as u16,
        close_all: AVK_END as u16,
        size,
        max_path: 255,
        ..DeviceInfo::zeroed()
    };
    let len = (size as usize).clamp(offset_of!(DeviceInfo, size), size_of::<DeviceInfo>());
    tracing::debug!("GetDeviceInfo buffer size={size} display={}x{}", device.width, device.height);
    core.write_bytes(info, &bytes_of(&device)[..len])
}

stub!(start_applet, "IShell.StartApplet", (this, class_id, flags, url), 0);

async fn close_applet(core: &mut ArmCore, _: &mut Context, this: u32, return_to_idle: u32) -> Result<u32> {
    tracing::debug!("IShell.CloseApplet({this:#x}, {return_to_idle:#x})");
    write_generic(core, this + offset_of!(Shell, closing) as u32, 1u32)?;
    Ok(SUCCESS)
}

async fn can_start_applet(core: &mut ArmCore, _: &mut Context, this: u32, class_id: u32) -> Result<u32> {
    tracing::debug!("IShell.CanStartApplet({this:#x}, {class_id:#x})");
    let state: Shell = read_generic(core, this)?;
    Ok(u32::from(class_id == state.class_id))
}

async fn active_applet(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IShell.ActiveApplet({this:#x})");
    read_generic(core, this + offset_of!(Shell, class_id) as u32)
}

stub!(enum_applet_init, "IShell.EnumAppletInit", (this));

stub!(enum_next_applet, "IShell.EnumNextApplet", (this, info), 0);

async fn set_timer(core: &mut ArmCore, ctx: &mut Context, this: u32, millis: u32, callback: u32, user: u32) -> Result<u32> {
    tracing::debug!("IShell.SetTimer({this:#x}, {millis:#x}, {callback:#x}, {user:#x})");
    if (millis as i32) < 0 {
        return Ok(EINVALIDTIME);
    }
    remove_timers(core, this, |timer| {
        timer.owner == this && timer.callback == callback && timer.args[0] == user
    })?;
    schedule(core, &ctx.system, this, this, millis, callback, &[user])?;
    Ok(SUCCESS)
}

async fn cancel_timer(core: &mut ArmCore, _: &mut Context, this: u32, callback: u32, user: u32) -> Result<u32> {
    tracing::debug!("IShell.CancelTimer({this:#x}, {callback:#x}, {user:#x})");
    remove_timers(core, this, |timer| {
        timer.owner == this && (callback == 0 || callback == timer.callback) && timer.args[0] == user
    })?;
    Ok(SUCCESS)
}

stub!(get_timer_expiration, "IShell.GetTimerExpiration", (this, callback, user), 0);

stub!(create_dialog, "IShell.CreateDialog", (this, file, id, info), 0);

stub!(get_active_dialog, "IShell.GetActiveDialog", (this), 0);

stub!(end_dialog, "IShell.EndDialog", (this), 0);

async fn load_res_string(core: &mut ArmCore, ctx: &mut Context, this: u32, file: u32, id: u32, buffer: u32, size: u32) -> Result<u32> {
    tracing::debug!("IShell.LoadResString({this:#x}, {file:#x}, {id:#x}, {buffer:#x}, {size:#x})");
    if buffer == 0 || (size as i32) < 2 {
        return Ok(0);
    }
    let Some(bytes) = resource_file(core, ctx, file).await? else {
        return Ok(0);
    };
    let Some(bar) = ResourceFile::parse(&bytes) else { return Ok(0) };
    let Some(text) = bar.string(id as u16) else { return Ok(0) };
    let mut chars = helpers::encode_wide(&text);
    chars.truncate(size as usize / 2 - 1);
    chars.push(0);
    core.write_bytes(buffer, cast_slice(&chars))?;
    Ok((chars.len() * 2) as u32)
}

async fn load_res_data(core: &mut ArmCore, ctx: &mut Context, this: u32, file: u32, id: u32, kind: u32) -> Result<u32> {
    tracing::debug!("IShell.LoadResData({this:#x}, {file:#x}, {id:#x}, {kind:#x})");
    let Some(bytes) = resource_file(core, ctx, file).await? else {
        return Ok(0);
    };
    let Some(data) = ResourceFile::parse(&bytes).and_then(|bar| bar.get(kind as u16, id as u16)) else {
        return Ok(0);
    };
    copy_resource(core, this, data, 0)
}

async fn load_res_object(core: &mut ArmCore, ctx: &mut Context, this: u32, file: u32, id: u32, class_id: u32) -> Result<u32> {
    tracing::debug!("IShell.LoadResObject({this:#x}, {file:#x}, {id:#x}, {class_id:#x})");
    let Some(bytes) = resource_file(core, ctx, file).await? else {
        return Ok(0);
    };
    let Some((mime, body)) = ResourceFile::parse(&bytes).and_then(|bar| bar.media(id as u16)) else {
        return Ok(0);
    };
    let state: Shell = read_generic(core, this)?;
    image::new(core, state.tables[IMAGE as usize], state.display, mime, body)
}

async fn free_res_data(core: &mut ArmCore, _: &mut Context, this: u32, data: u32) -> Result<()> {
    tracing::debug!("IShell.FreeResData({this:#x}, {data:#x})");
    helpers::free(core, this, data)
}

#[allow(clippy::too_many_arguments)]
async fn send_event(core: &mut ArmCore, ctx: &mut Context, this: u32, flags: u32, class_id: u32, event: u32, word: u32, data: u32) -> Result<u32> {
    tracing::debug!("IShell.SendEvent({this:#x}, {flags:#x}, {class_id:#x}, {event:#x}, {word:#x}, {data:#x})");
    let state: Shell = read_generic(core, this)?;
    if class_id != 0 && class_id != state.class_id {
        return Ok(0);
    }
    let args = [state.applet, event, word, data];
    if flags & EVTFLG_ASYNC == 0 {
        return invoke(core, "IApplet.HandleEvent", offset_of!(AppletVtable, handle_event), &args).await;
    }
    if flags & EVTFLG_UNIQUE != 0 {
        remove_timers(core, this, |t| t.callback == 0 && t.args == args)?;
    }
    schedule(core, &ctx.system, this, this, 0, 0, &args)?;
    Ok(1)
}

stub!(beep, "IShell.Beep", (this, beep, loud), 0);

stub!(get_prefs, "IShell.GetPrefs", (this, class_id, version, prefs, size), 0);

stub!(set_prefs, "IShell.SetPrefs", (this, class_id, version, prefs, size), 0);

stub!(get_item_style, "IShell.GetItemStyle", (this, kind, normal, selected));

stub!(prompt, "IShell.Prompt", (this, info), 0);

stub!(message_box, "IShell.MessageBox", (this, file, title, text), 0);

stub!(message_box_text, "IShell.MessageBoxText", (this, title, text), 0);

stub!(set_alarm, "IShell.SetAlarm", (this, class_id, code, minutes), 0);

stub!(cancel_alarm, "IShell.CancelAlarm", (this, class_id, code), 0);

stub!(alarms_active, "IShell.AlarmsActive", (this), 0);

stub!(get_handler, "IShell.GetHandler", (this, class_id, input), 0);

stub!(register_handler, "IShell.RegisterHandler", (this, base, input, handler), 0);

stub!(register_notify, "IShell.RegisterNotify", (this, notify_class, class_id, mask), 0);

stub!(notify, "IShell.Notify", (this, class_id, mask, data), 0);

stub!(resume, "IShell.Resume", (this, callback));

stub!(force_exit, "IShell.ForceExit", (this), 0);

stub!(get_position, "IShell.GetPosition", (this, accuracy, callback, user), 0);

stub!(check_priv_level, "IShell.CheckPrivLevel", (this, privilege, query_only), 0);

stub!(is_valid_resource, "IShell.IsValidResource", (this, file, id, kind, base_class), 0);

#[allow(clippy::too_many_arguments)]
async fn load_res_data_ex(core: &mut ArmCore, ctx: &mut Context, this: u32, file: u32, id: u32, kind: u32, buffer: u32, size: u32) -> Result<u32> {
    tracing::debug!("IShell.LoadResDataEx({this:#x}, {file:#x}, {id:#x}, {kind:#x}, {buffer:#x}, {size:#x})");
    if size == 0 {
        return Ok(0);
    }
    let Some(bytes) = resource_file(core, ctx, file).await? else {
        return Ok(0);
    };
    let Some(data) = ResourceFile::parse(&bytes).and_then(|bar| bar.get(kind as u16, id as u16)) else {
        return Ok(0);
    };
    let capacity = if buffer != 0 && buffer != u32::MAX {
        read_generic(core, size)?
    } else {
        0u32
    };
    write_generic(core, size, data.len() as u32)?;
    if buffer == u32::MAX || (buffer != 0 && capacity < data.len() as u32) {
        return Ok(0);
    }
    copy_resource(core, this, data, buffer)
}
