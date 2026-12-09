use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::{Context, Method, Object, allocate};

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    register_notify,
    set,
    get,
    set_device,
    play_tone,
    play_tone_list,
    play_freq_tone,
    stop_tone,
    vibrate,
    stop_vibrate,
    set_volume,
    get_volume
];

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Sound {
    object: Object,
    callback: u32,
    user: u32,
}

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(
        core,
        Sound {
            object: Object { vt, refs: 1 },
            ..Sound::zeroed()
        },
    )
}

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISOUND_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISOUND_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<Sound>() as u32)?;
    }
    Ok(refs)
}

async fn register_notify(core: &mut ArmCore, _: &mut Context, this: u32, callback: u32, user: u32) -> Result<()> {
    tracing::debug!("ISOUND_RegisterNotify({this:#x}, {callback:#x}, {user:#x})");
    let mut sound: Sound = read_generic(core, this)?;
    sound.callback = callback;
    sound.user = user;
    write_generic(core, this, sound)
}

stub!(set, "ISOUND_Set", (this, info), 0);
stub!(get, "ISOUND_Get", (this, info));
stub!(set_device, "ISOUND_SetDevice", (this));
stub!(play_tone, "ISOUND_PlayTone", (this, tone_data));
stub!(play_tone_list, "ISOUND_PlayToneList", (this, tones, count));
stub!(play_freq_tone, "ISOUND_PlayFreqTone", (this, high, low, duration));
stub!(stop_tone, "ISOUND_StopTone", (this));

async fn vibrate(_: &mut ArmCore, ctx: &mut Context, this: u32, duration: u32) -> Result<()> {
    tracing::debug!("ISOUND_Vibrate({this:#x}, {duration:#x})");
    ctx.system.platform().vibrate(u64::from(duration as u16), 100);
    Ok(())
}

async fn stop_vibrate(_: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<()> {
    tracing::debug!("ISOUND_StopVibrate({this:#x})");
    ctx.system.platform().vibrate(0, 0);
    Ok(())
}

stub!(set_volume, "ISOUND_SetVolume", (this, volume));
stub!(get_volume, "ISOUND_GetVolume", (this));
