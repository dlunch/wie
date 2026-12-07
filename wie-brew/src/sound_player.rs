use alloc::{vec, vec::Vec};
use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wie_backend::System;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, Result, WieError, read_generic, read_null_terminated_string_bytes, write_generic};

use crate::{Context, Method, Object, allocate, file, shell};

const SDT_FILE: u32 = 1;
const SDT_BUFFER: u32 = 2;

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    register_notify,
    set,
    play,
    stop,
    rewind,
    fast_forward,
    pause,
    resume,
    set_tempo,
    set_tune,
    set_volume,
    get_volume,
    get_total_time,
    set_sound_device,
    set_stream,
    set_info,
    get_info
];

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Player {
    object: Object,
    callback: u32,
    user: u32,
    handle: u32,
    loaded: u32,
    end: u64,
}

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(
        core,
        Player {
            object: Object { vt, refs: 1 },
            ..Player::zeroed()
        },
    )
}

async fn sound_data(core: &ArmCore, system: &System, source: u32, data: u32) -> Result<Option<Vec<u8>>> {
    if data == 0 {
        return Ok(None);
    }
    match source {
        SDT_FILE => {
            let name = read_null_terminated_string_bytes(core, data)?;
            let name = file::path(&name);
            let Some(len) = system.filesystem().size(&name).await? else {
                return Ok(None);
            };
            let mut bytes = vec![0; len];
            let count = system.filesystem().read(&name, 0, len, &mut bytes).await?;
            Ok((count == Some(len)).then_some(bytes))
        }
        SDT_BUFFER => {
            let header: [u8; 8] = read_generic(core, data)?;
            if &header[..4] != b"MMMD" {
                return Ok(None);
            }
            let body = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
            let mut bytes = header.to_vec();
            let mut chunk = [0u8; 4096];
            let mut offset = 0;
            while offset < body {
                let size = ((body - offset) as usize).min(chunk.len());
                core.read_bytes(data.wrapping_add(8).wrapping_add(offset), &mut chunk[..size])?;
                bytes.extend_from_slice(&chunk[..size]);
                offset += size as u32;
            }
            Ok(Some(bytes))
        }
        _ => Ok(None),
    }
}

const AEE_SOUNDPLAYER_STATUS_CB: u32 = 0;
const AEE_SOUNDPLAYER_PLAY_CB: u32 = 1;
const AEE_SOUNDPLAYER_SUCCESS: u32 = 1;
const AEE_SOUNDPLAYER_DONE: u32 = 14;
const AEE_SOUNDPLAYER_FAILURE: u32 = 15;

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISOUNDPLAYER_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ISOUNDPLAYER_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs != 0 {
        return Ok(refs);
    }
    let player: Player = read_generic(core, this)?;
    shell::cancel_owner(core, ctx.shell, this)?;
    if player.loaded != 0 {
        ctx.system
            .audio()
            .close(player.handle)
            .map_err(|_| WieError::FatalError("Invalid player handle".into()))?;
    }
    Allocator::free(core, this, size_of::<Player>() as u32)?;
    Ok(0)
}

async fn register_notify(core: &mut ArmCore, ctx: &mut Context, this: u32, callback: u32, user: u32) -> Result<()> {
    tracing::debug!("ISOUNDPLAYER_RegisterNotify({this:#x}, {callback:#x}, {user:#x})");
    let mut player: Player = read_generic(core, this)?;
    shell::cancel_owner(core, ctx.shell, this)?;
    player.callback = callback;
    player.user = user;
    write_generic(core, this, player)
}

async fn set(core: &mut ArmCore, ctx: &mut Context, this: u32, source: u32, data: u32) -> Result<()> {
    tracing::debug!("ISOUNDPLAYER_Set({this:#x}, {source:#x}, {data:#x})");
    let mut player: Player = read_generic(core, this)?;
    shell::cancel_owner(core, ctx.shell, this)?;
    if player.loaded != 0 {
        ctx.system
            .audio()
            .close(player.handle)
            .map_err(|_| WieError::FatalError("Invalid player handle".into()))?;
    }
    player.end = 0;
    player.loaded = 0;
    if let Some(bytes) = sound_data(core, &ctx.system, source, data).await?
        && bytes.starts_with(b"MMMD")
        && let Ok(handle) = ctx.system.audio().load_smaf(&bytes)
    {
        player.loaded = 1;
        player.handle = handle;
    }
    write_generic(core, this, player)
}

async fn play(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<()> {
    tracing::debug!("ISOUNDPLAYER_Play({this:#x})");
    let mut player: Player = read_generic(core, this)?;
    shell::cancel_owner(core, ctx.shell, this)?;
    let duration = (player.loaded != 0).then(|| ctx.system.audio().play(player.handle, false).ok()).flatten();
    if player.callback != 0 {
        let status = if duration.is_some() {
            AEE_SOUNDPLAYER_SUCCESS
        } else {
            AEE_SOUNDPLAYER_FAILURE
        };
        shell::schedule(
            core,
            &ctx.system,
            ctx.shell,
            this,
            0,
            player.callback,
            &[player.user, AEE_SOUNDPLAYER_PLAY_CB, status, 0],
        )?;
    }
    if let Some(duration) = duration {
        player.end = ctx.system.platform().now().raw() + duration;
        if player.callback != 0 {
            shell::schedule(
                core,
                &ctx.system,
                ctx.shell,
                this,
                duration as u32,
                player.callback,
                &[player.user, AEE_SOUNDPLAYER_PLAY_CB, AEE_SOUNDPLAYER_DONE, 0],
            )?;
        }
    }
    write_generic(core, this, player)
}

async fn stop(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<()> {
    tracing::debug!("ISOUNDPLAYER_Stop({this:#x})");
    let mut player: Player = read_generic(core, this)?;
    shell::cancel_owner(core, ctx.shell, this)?;
    let playing = player.loaded != 0 && player.end > ctx.system.platform().now().raw();
    if playing {
        ctx.system.audio().stop(player.handle);
    }
    player.end = 0;
    if player.callback != 0 {
        let status = if playing { AEE_SOUNDPLAYER_SUCCESS } else { AEE_SOUNDPLAYER_FAILURE };
        shell::schedule(
            core,
            &ctx.system,
            ctx.shell,
            this,
            0,
            player.callback,
            &[player.user, AEE_SOUNDPLAYER_STATUS_CB, status, 0],
        )?;
        if playing {
            shell::schedule(
                core,
                &ctx.system,
                ctx.shell,
                this,
                0,
                player.callback,
                &[player.user, AEE_SOUNDPLAYER_PLAY_CB, AEE_SOUNDPLAYER_DONE, 0],
            )?;
        }
    }
    write_generic(core, this, player)
}

stub!(rewind, "ISOUNDPLAYER_Rewind", (this, time));
stub!(fast_forward, "ISOUNDPLAYER_FastForward", (this, time));
stub!(pause, "ISOUNDPLAYER_Pause", (this));
stub!(resume, "ISOUNDPLAYER_Resume", (this));
stub!(set_tempo, "ISOUNDPLAYER_SetTempo", (this, tempo));
stub!(set_tune, "ISOUNDPLAYER_SetTune", (this, step));
stub!(set_volume, "ISOUNDPLAYER_SetVolume", (this, volume));
stub!(get_volume, "ISOUNDPLAYER_GetVolume", (this));
stub!(get_total_time, "ISOUNDPLAYER_GetTotalTime", (this));
stub!(set_sound_device, "ISOUNDPLAYER_SetSoundDevice", (this, device, ear_mute, mic_mute));
stub!(set_stream, "ISOUNDPLAYER_SetStream", (this, stream));
stub!(set_info, "ISOUNDPLAYER_SetInfo", (this, info), 0);
stub!(get_info, "ISOUNDPLAYER_GetInfo", (this, info), 0);
