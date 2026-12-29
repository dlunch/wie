use alloc::{format, vec, vec::Vec};
use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};

use wie_backend::System;
use wie_core_arm::{Allocator, ArmCore, HEAP_SIZE};
use wie_util::{ByteRead, ByteWrite, Result, read_generic, read_null_terminated_string_bytes, write_generic};

use crate::{
    AppletVtable, BILL, Context, DATABASE, DBMGR, DBRECORD, FILE, FILEMGR, GRAPHICS, HEAP, IMAGE, KTF_SYSTEM, MEDIA, MEMASTREAM, Method, NET, Object,
    PLAYER, SOCKET, SOUND, TAPI, TEXT, WEBUTIL, allocate,
    archive::{AppletInfo, ResourceFile},
    billing, db_mgr, file, file_mgr, graphics, heap, helpers, image, invoke, media, mem_astream, net_mgr,
    sdk::{
        AEECLSID_DBMGR, AEECLSID_DISPLAY, AEECLSID_EB_KTF_COM, AEECLSID_EB_KTF_SYSTEM, AEECLSID_FILEMGR, AEECLSID_GRAPHICS, AEECLSID_HEAP,
        AEECLSID_MEDIAMIDI, AEECLSID_MEMASTREAM, AEECLSID_NET, AEECLSID_SOUND, AEECLSID_SOUNDPLAYER, AEECLSID_TAPI, AEECLSID_TEXTCTL,
        AEECLSID_WEBUTIL, AEECLSID_WINBMP, AVK_CLR, AVK_END, ECLASSNOTSUPPORT, EFAILED, EINVALIDTIME, EUNSUPPORTED, HTYPE_VIEWER, SUCCESS,
    },
    sound, sound_player, tapi, text_ctl, web_util,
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
    pub allocations: u32,
    pub display: u32,
    pub module: u32,
    pub applet: u32,
    pub closing: u32,
    pub timers: u32,
    pub tables: [u32; 24],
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

// AEEDeviceInfo of BREW 1.0.2. Apps may leave the size field uninitialized, so a longer record overwrites their stack.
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
    (AEECLSID_GRAPHICS, |core, state, _| {
        graphics::new(core, state.tables[GRAPHICS as usize], state.display)
    }),
    (AEECLSID_TEXTCTL, |core, state, shell| {
        text_ctl::new(core, state.tables[TEXT as usize], shell)
    }),
    (AEECLSID_TAPI, |core, state, _| tapi::new(core, state.tables[TAPI as usize])),
    (AEECLSID_DBMGR, |core, state, _| {
        db_mgr::new(
            core,
            state.tables[DBMGR as usize],
            state.tables[DATABASE as usize],
            state.tables[DBRECORD as usize],
        )
    }),
    (AEECLSID_MEMASTREAM, |core, state, _| {
        mem_astream::new(core, state.tables[MEMASTREAM as usize])
    }),
    (AEECLSID_WINBMP, |core, state, _| {
        image::new(core, state.tables[IMAGE as usize], state.display)
    }),
    (AEECLSID_WEBUTIL, |core, state, _| web_util::new(core, state.tables[WEBUTIL as usize])),
    (AEECLSID_MEDIAMIDI, |core, state, _| media::new(core, state.tables[MEDIA as usize])),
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
    register_system_callback,
    detect_type,
    get_device_info_ex,
    get_class_item_id,
    obsolete,
    get_property,
    set_property,
    register_event,
    reset,
    app_is_in_group,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISHELL_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISHELL_Release({this:#x})");
    Object::release(core, this)
}

async fn create_instance(core: &mut ArmCore, _: &mut Context, this: u32, class_id: u32, out: u32) -> Result<u32> {
    tracing::debug!("ISHELL_CreateInstance({this:#x}, {class_id:#x}, {out:#x})");
    let Some((_, constructor)) = CLASSES.iter().find(|(cls, _)| *cls == class_id) else {
        tracing::warn!("stub ISHELL_CreateInstance({this:#x}, {class_id:#x}, {out:#x})");
        write_generic(core, out, 0u32)?;
        return Ok(ECLASSNOTSUPPORT);
    };
    let state: Shell = read_generic(core, this)?;
    let object = constructor(core, &state, this)?;
    write_generic(core, out, object)?;
    Ok(SUCCESS)
}

async fn query_class(core: &mut ArmCore, _: &mut Context, this: u32, class_id: u32, info: u32) -> Result<u32> {
    tracing::debug!("ISHELL_QueryClass({this:#x}, {class_id:#x}, {info:#x})");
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
    tracing::debug!("ISHELL_GetDeviceInfo({this:#x}, {info:#x})");
    let screen = ctx.system.platform().screen();
    let size: u16 = read_generic(core, info + offset_of!(DeviceInfo, size) as u32)?;
    let device = DeviceInfo {
        width: screen.width() as u16,
        height: screen.height() as u16,
        encoding: AEE_ENC_KSC5601,
        depth: 16,
        ram: HEAP_SIZE,
        flags: FLIP | VIBRATOR | EXT_SPEAKER | MIDI,
        language: LNG_KOREAN,
        close_key: AVK_CLR as u16,
        close_all: AVK_END as u16,
        size,
        max_path: 255,
        ..DeviceInfo::zeroed()
    };
    let len = (size as usize).clamp(offset_of!(DeviceInfo, size), size_of::<DeviceInfo>());
    tracing::debug!("ISHELL_GetDeviceInfo buffer size={size} display={}x{}", device.width, device.height);
    core.write_bytes(info, &bytes_of(&device)[..len])
}

stub!(start_applet, "ISHELL_StartApplet", (this, class_id, flags, url), 0);

async fn close_applet(core: &mut ArmCore, _: &mut Context, this: u32, return_to_idle: u32) -> Result<u32> {
    tracing::debug!("ISHELL_CloseApplet({this:#x}, {return_to_idle:#x})");
    write_generic(core, this + offset_of!(Shell, closing) as u32, 1u32)?;
    Ok(SUCCESS)
}

async fn can_start_applet(core: &mut ArmCore, _: &mut Context, this: u32, class_id: u32) -> Result<u32> {
    tracing::debug!("ISHELL_CanStartApplet({this:#x}, {class_id:#x})");
    let state: Shell = read_generic(core, this)?;
    Ok(u32::from(class_id == state.class_id))
}

async fn active_applet(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISHELL_ActiveApplet({this:#x})");
    read_generic(core, this + offset_of!(Shell, class_id) as u32)
}

stub!(enum_applet_init, "ISHELL_EnumAppletInit", (this));

stub!(enum_next_applet, "ISHELL_EnumNextApplet", (this, info), 0);

async fn set_timer(core: &mut ArmCore, ctx: &mut Context, this: u32, millis: u32, callback: u32, user: u32) -> Result<u32> {
    tracing::debug!("ISHELL_SetTimer({this:#x}, {millis:#x}, {callback:#x}, {user:#x})");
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
    tracing::debug!("ISHELL_CancelTimer({this:#x}, {callback:#x}, {user:#x})");
    remove_timers(core, this, |timer| {
        timer.owner == this && (callback == 0 || callback == timer.callback) && timer.args[0] == user
    })?;
    Ok(SUCCESS)
}

async fn get_timer_expiration(core: &mut ArmCore, ctx: &mut Context, this: u32, callback: u32, user: u32) -> Result<u32> {
    tracing::debug!("ISHELL_GetTimerExpiration({this:#x}, {callback:#x}, {user:#x})");
    let mut ptr: u32 = read_generic(core, this + offset_of!(Shell, timers) as u32)?;
    while ptr != 0 {
        let timer: Timer = read_generic(core, ptr)?;
        if timer.owner == this && timer.callback == callback && timer.args[0] == user {
            return Ok(timer.deadline.saturating_sub(ctx.system.platform().now().raw()) as u32);
        }
        ptr = timer.next;
    }
    Ok(0)
}

stub!(create_dialog, "ISHELL_CreateDialog", (this, file, id, info), 0);

stub!(get_active_dialog, "ISHELL_GetActiveDialog", (this), 0);

stub!(end_dialog, "ISHELL_EndDialog", (this), 0);

async fn load_res_string(core: &mut ArmCore, ctx: &mut Context, this: u32, file: u32, id: u32, buffer: u32, size: u32) -> Result<u32> {
    tracing::debug!("ISHELL_LoadResString({this:#x}, {file:#x}, {id:#x}, {buffer:#x}, {size:#x})");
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
    tracing::debug!("ISHELL_LoadResData({this:#x}, {file:#x}, {id:#x}, {kind:#x})");
    let Some(bytes) = resource_file(core, ctx, file).await? else {
        return Ok(0);
    };
    let Some(data) = ResourceFile::parse(&bytes).and_then(|bar| bar.get(kind as u16, id as u16)) else {
        return Ok(0);
    };
    copy_resource(core, this, data, 0)
}

async fn load_res_object(core: &mut ArmCore, ctx: &mut Context, this: u32, file: u32, id: u32, class_id: u32) -> Result<u32> {
    tracing::debug!("ISHELL_LoadResObject({this:#x}, {file:#x}, {id:#x}, {class_id:#x})");
    let Some(bytes) = resource_file(core, ctx, file).await? else {
        return Ok(0);
    };
    let Some((mime, body)) = ResourceFile::parse(&bytes).and_then(|bar| bar.media(id as u16)) else {
        return Ok(0);
    };
    let state: Shell = read_generic(core, this)?;
    image::from_resource(core, state.tables[IMAGE as usize], state.display, mime, body)
}

async fn free_res_data(core: &mut ArmCore, _: &mut Context, this: u32, data: u32) -> Result<()> {
    tracing::debug!("ISHELL_FreeResData({this:#x}, {data:#x})");
    helpers::free(core, this, data)
}

#[allow(clippy::too_many_arguments)]
async fn send_event(core: &mut ArmCore, ctx: &mut Context, this: u32, flags: u32, class_id: u32, event: u32, word: u32, data: u32) -> Result<u32> {
    tracing::debug!("ISHELL_SendEvent({this:#x}, {flags:#x}, {class_id:#x}, {event:#x}, {word:#x}, {data:#x})");
    let state: Shell = read_generic(core, this)?;
    if class_id != 0 && class_id != state.class_id {
        return Ok(0);
    }
    let args = [state.applet, event, word, data];
    if flags & EVTFLG_ASYNC == 0 {
        return invoke(core, "IAPPLET_HandleEvent", offset_of!(AppletVtable, handle_event), &args).await;
    }
    if flags & EVTFLG_UNIQUE != 0 {
        remove_timers(core, this, |t| t.callback == 0 && t.args == args)?;
    }
    schedule(core, &ctx.system, this, this, 0, 0, &args)?;
    Ok(1)
}

stub!(beep, "ISHELL_Beep", (this, beep, loud), 0);

async fn get_prefs(core: &mut ArmCore, ctx: &mut Context, this: u32, class_id: u32, version: u32, prefs: u32, size: u32) -> Result<u32> {
    tracing::debug!("ISHELL_GetPrefs({this:#x}, {class_id:#x}, {version:#x}, {prefs:#x}, {size:#x})");
    let system = &ctx.system;
    let name = format!("prefs-{class_id:08x}");
    let store = system.platform().database_repository().open(&name, system.pid()).await?;
    let Some(data) = store.get(version).await? else {
        return Ok(EFAILED);
    };
    core.write_bytes(prefs, &data[..data.len().min(size as usize)])?;
    Ok(SUCCESS)
}

async fn set_prefs(core: &mut ArmCore, ctx: &mut Context, this: u32, class_id: u32, version: u32, prefs: u32, size: u32) -> Result<u32> {
    tracing::debug!("ISHELL_SetPrefs({this:#x}, {class_id:#x}, {version:#x}, {prefs:#x}, {size:#x})");
    let mut data = vec![0; size as usize];
    core.read_bytes(prefs, &mut data)?;
    let system = &ctx.system;
    let name = format!("prefs-{class_id:08x}");
    system.platform().database_repository().create(&name, system.pid()).await?;
    let mut store = system.platform().database_repository().open(&name, system.pid()).await?;
    store.set(version, &data).await?;
    Ok(SUCCESS)
}

stub!(get_item_style, "ISHELL_GetItemStyle", (this, kind, normal, selected));

stub!(prompt, "ISHELL_Prompt", (this, info), 0);

stub!(message_box, "ISHELL_MessageBox", (this, file, title, text), 0);

stub!(message_box_text, "ISHELL_MessageBoxText", (this, title, text), 0);

stub!(set_alarm, "ISHELL_SetAlarm", (this, class_id, code, minutes), 0);

stub!(cancel_alarm, "ISHELL_CancelAlarm", (this, class_id, code), 0);

stub!(alarms_active, "ISHELL_AlarmsActive", (this), 0);

async fn get_handler(core: &mut ArmCore, _: &mut Context, this: u32, class_id: u32, input: u32) -> Result<u32> {
    tracing::debug!("ISHELL_GetHandler({this:#x}, {class_id:#x}, {input:#x})");
    if class_id == HTYPE_VIEWER && read_null_terminated_string_bytes(core, input)? == b"image/bmp" {
        return Ok(AEECLSID_WINBMP);
    }
    Ok(0)
}

stub!(register_handler, "ISHELL_RegisterHandler", (this, base, input, handler), 0);

stub!(register_notify, "ISHELL_RegisterNotify", (this, notify_class, class_id, mask), 0);

stub!(notify, "ISHELL_Notify", (this, class_id, mask, data), 0);

stub!(resume, "ISHELL_Resume", (this, callback));

stub!(force_exit, "ISHELL_ForceExit", (this), 0);

stub!(get_position, "ISHELL_GetPosition", (this, accuracy, callback, user), 0);

stub!(check_priv_level, "ISHELL_CheckPrivLevel", (this, privilege, query_only), 0);

stub!(is_valid_resource, "ISHELL_IsValidResource", (this, file, id, kind, base_class), 0);

#[allow(clippy::too_many_arguments)]
async fn load_res_data_ex(core: &mut ArmCore, ctx: &mut Context, this: u32, file: u32, id: u32, kind: u32, buffer: u32, size: u32) -> Result<u32> {
    tracing::debug!("ISHELL_LoadResDataEx({this:#x}, {file:#x}, {id:#x}, {kind:#x}, {buffer:#x}, {size:#x})");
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

stub!(register_system_callback, "ISHELL_RegisterSystemCallback", (this, callback, kind));

stub!(detect_type, "ISHELL_DetectType", (this, buffer, size, name, mime), EUNSUPPORTED);

stub!(get_device_info_ex, "ISHELL_GetDeviceInfoEx", (this, item, buffer, size), EUNSUPPORTED);

stub!(get_class_item_id, "ISHELL_GetClassItemID", (this, class_id), 0);

stub!(obsolete, "ISHELL_Obsolete", (this), EUNSUPPORTED);

stub!(get_property, "ISHELL_GetProperty", (this, class_id, id, destination, size), EUNSUPPORTED);

stub!(set_property, "ISHELL_SetProperty", (this, class_id, id, source, size), EUNSUPPORTED);

stub!(register_event, "ISHELL_RegisterEvent", (this, name, count), 0);

stub!(reset, "ISHELL_Reset", (this, kind), EUNSUPPORTED);

stub!(app_is_in_group, "ISHELL_AppIsInGroup", (this, app, group), EFAILED);

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use bytemuck::Zeroable;

    use test_utils::{TestClock, TestPlatform};
    use wie_backend::{DefaultTaskRunner, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, read_generic, write_generic};

    use crate::{
        Context, allocate,
        sdk::{EFAILED, SUCCESS},
    };

    use super::{Shell, get_prefs, get_timer_expiration, set_prefs, set_timer};

    fn context(platform: TestPlatform) -> Result<(ArmCore, Context)> {
        let mut core = ArmCore::new(Default::default())?;
        Allocator::init(&mut core)?;
        let shell = allocate(&mut core, Shell::zeroed())?;
        let system = System::new(Box::new(platform), "test-pid", "test-aid", DefaultTaskRunner);
        Ok((core, Context { system, shell }))
    }

    #[futures_test::test]
    async fn timer_expiration_counts_down_to_zero() -> Result<()> {
        let clock = TestClock::new();
        let (mut core, mut ctx) = context(TestPlatform::with_clock(clock.clone()))?;
        let shell = ctx.shell;
        set_timer(&mut core, &mut ctx, shell, 50, 0x1000, 1).await?;
        set_timer(&mut core, &mut ctx, shell, 100, 0x1000, 2).await?;
        clock.advance(30);
        assert_eq!(get_timer_expiration(&mut core, &mut ctx, shell, 0x1000, 2).await?, 70);
        assert_eq!(get_timer_expiration(&mut core, &mut ctx, shell, 0x2000, 2).await?, 0);
        clock.advance(100);
        assert_eq!(get_timer_expiration(&mut core, &mut ctx, shell, 0x1000, 2).await?, 0);
        Ok(())
    }

    #[futures_test::test]
    async fn prefs_are_kept_per_class_and_version() -> Result<()> {
        let (mut core, mut ctx) = context(TestPlatform::new())?;
        let shell = ctx.shell;
        let prefs = Allocator::alloc(&mut core, 8)?;
        write_generic(&mut core, prefs, [1u32, 2])?;
        assert_eq!(set_prefs(&mut core, &mut ctx, shell, 0x0100_0000, 1, prefs, 8).await?, SUCCESS);
        write_generic(&mut core, prefs, [3u32, 4])?;
        for (class_id, version) in [(0x0100_0000, 2), (0x0100_0001, 1)] {
            assert_eq!(get_prefs(&mut core, &mut ctx, shell, class_id, version, prefs, 8).await?, EFAILED);
        }
        assert_eq!(get_prefs(&mut core, &mut ctx, shell, 0x0100_0000, 1, prefs, 4).await?, SUCCESS);
        assert_eq!(read_generic::<[u32; 2], _>(&core, prefs)?, [1, 4]);
        Ok(())
    }
}
