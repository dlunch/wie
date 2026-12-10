use alloc::vec;
use core::mem::offset_of;

use bytemuck::{Pod, Zeroable};

use wipi_types::wipic::{WIPICError, WIPICWord};

use wie_backend::AudioHandle;
use wie_util::{Result, read_generic, write_generic};

use crate::{
    WIPICMethodResult,
    context::WIPICContext,
    globals::{CLIPS_HEAD, LAST_CLIP_ID},
};

const NO_AUDIO_HANDLE: AudioHandle = AudioHandle::MAX;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MdaClip {
    clip_id: i32,
    h_proc: i32,
    r#type: i8,
    in_use: u8, // bool
    _padding1: [u8; 2],
    dev_id: i32,

    x: i32,
    y: i32,
    w: i32,
    h: i32,
    vol: i32,
    mute: u8, // bool
    _padding2: [u8; 3],
    watermark: i32,
    position: i32,
    quality: i32,
    mode: i32,
    state: i32,
    penpot: i32,
    num_slave: i32,

    clip_slave: WIPICWord, // MC_MdaClip**

    audio_tone_saved_len: i32,
    audio_tone_len: i32,
    audio_tone: WIPICWord,          // MC_MdaToneType*
    audio_tone_duration: WIPICWord, // M_Int32 *

    audio_freq_saved_len: i32,
    audio_freq_len: i32,
    audio_hi_freq: WIPICWord,       // M_Int32 *
    audio_low_freq: WIPICWord,      // M_Int32 *
    audio_freq_duration: WIPICWord, // M_Int32 *

    sound_data_saved_len: i32,
    sound_data_len: i32,
    sound_data: WIPICWord, // M_Byte *

    original_volume: i32,

    pos: u8,
    _padding3: [u8; 3],
    codec_config_data_size: i32,
    codec_config_data: WIPICWord, // M_Byte *
    tick_duration: i32,

    b_control: u8, // bool
    _padding4: [u8; 3],

    movie_record_size_width: i32,
    movie_record_size_height: i32,
    max_record_length: i32,

    temp_record_space: WIPICWord, // M_Byte *
    temp_record_space_size: i32,
    temp_record_size: i32,

    next_ptr: WIPICWord, // MC_MdaClip*

    mda_id: i32,
    device_info: i32,

    // not in sdk, for internal usage
    handle: AudioHandle,
}

// Look up the address before reading it: released storage may belong to another allocation.
fn find_clip_link(context: &dyn WIPICContext, clip: WIPICWord) -> Result<Option<WIPICWord>> {
    let mut link = CLIPS_HEAD;
    loop {
        let ptr: WIPICWord = read_generic(context, link)?;
        if ptr == 0 {
            return Ok(None);
        }
        if ptr == clip {
            return Ok(Some(link));
        }
        link = ptr + offset_of!(MdaClip, next_ptr) as u32;
    }
}

pub async fn clip_create(context: &mut dyn WIPICContext, ptr_type: WIPICWord, buf_size: WIPICWord, callback: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("MC_mdaClipCreate({ptr_type:#x}, {buf_size:#x}, {callback:#x})");

    if buf_size == 0 {
        return Ok(0);
    }

    let clip = context.alloc_raw(size_of::<MdaClip>() as u32)?;

    let clip_id = read_generic::<i32, _>(context, LAST_CLIP_ID)?.wrapping_add(1);
    let record = MdaClip {
        clip_id,
        next_ptr: read_generic(context, CLIPS_HEAD)?,
        handle: NO_AUDIO_HANDLE,
        ..MdaClip::zeroed()
    };
    write_generic(context, clip, record)?;
    write_generic(context, LAST_CLIP_ID, clip_id)?;
    write_generic(context, CLIPS_HEAD, clip)?;

    Ok(clip)
}

pub async fn clip_free(context: &mut dyn WIPICContext, clip: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_mdaClipFree({clip:#x})");

    let Some(link) = find_clip_link(context, clip)? else {
        return Err(WIPICError::Invalid.into());
    };
    let record: MdaClip = read_generic(context, clip)?;
    write_generic(context, link, record.next_ptr)?;

    context.free_raw(clip, size_of::<MdaClip>() as u32)?;
    if record.handle != NO_AUDIO_HANDLE {
        context.system().audio().close(record.handle).map_err(|_| WIPICError::Invalid)?;
    }

    Ok(0)
}

pub async fn clip_get_type(_context: &mut dyn WIPICContext, clip: WIPICWord, buf: WIPICWord, buf_size: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaClipGetType({clip:#x}, {buf:#x}, {buf_size:#x})");

    Ok(0)
}

pub async fn get_mute_state(_context: &mut dyn WIPICContext, source: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaGetMuteState({source:#x})");

    Ok(0)
}

pub async fn clip_get_info(
    _context: &mut dyn WIPICContext,
    clip: WIPICWord,
    command: WIPICWord,
    buf: WIPICWord,
    buf_size: WIPICWord,
) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_mdaClipGetInfo({clip:#x}, {command:#x}, {buf:#x}, {buf_size:#x})");

    Ok(0)
}

pub async fn clip_put_data(context: &mut dyn WIPICContext, ptr_clip: WIPICWord, buf: WIPICWord, buf_size: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_mdaClipPutData({ptr_clip:#x}, {buf:#x}, {buf_size:#x})");

    if find_clip_link(context, ptr_clip)?.is_none() {
        return Err(WIPICError::Invalid.into());
    }

    let mut data = vec![0; buf_size as _];
    context.read_bytes(buf, &mut data)?;

    let mut clip: MdaClip = read_generic(context, ptr_clip)?;
    let handle = {
        let mut audio = context.system().audio();
        if clip.handle == NO_AUDIO_HANDLE {
            audio.load_smaf(&data)
        } else {
            audio.replace_smaf(clip.handle, &data).map(|()| clip.handle)
        }
    };
    clip.handle = match handle {
        Ok(handle) => handle,
        Err(error) => {
            tracing::error!("Failed to load audio: {error:?}");
            return Ok(0);
        }
    };
    write_generic(context, ptr_clip, clip)?;

    Ok(buf_size as _)
}

pub async fn clip_get_data(_context: &mut dyn WIPICContext, clip: WIPICWord, buf: WIPICWord, buf_size: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaClipGetData({clip:#x}, {buf:#x}, {buf_size:#x})");

    Ok(0)
}

pub async fn clip_clear_data(_context: &mut dyn WIPICContext, clip: WIPICWord) -> Result<i32> {
    tracing::warn!("stub MC_mdaClipClearData({clip:#x})");
    Ok(0)
}

pub async fn clip_set_position(_context: &mut dyn WIPICContext, clip: WIPICWord, ms: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaClipSetPosition({clip:#x}, {ms:#x})");

    Ok(0)
}

pub async fn clip_get_volume(context: &mut dyn WIPICContext, clip: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("MC_mdaClipGetVolume({clip:#x})");

    Ok(context.system().audio().volume() as _)
}

// Clips have no volume of their own: every clip shares the device volume, which the specification allows for a
// device whose clips cannot be set independently.
pub async fn clip_set_volume(context: &mut dyn WIPICContext, clip: WIPICWord, volume: i32) -> Result<WIPICWord> {
    tracing::debug!("MC_mdaClipSetVolume({clip:#x}, {volume})");

    if clip != 0 {
        context.system().audio().set_volume(volume.clamp(0, 100) as _);
    }

    Ok(0)
}

pub async fn get_volume(context: &mut dyn WIPICContext) -> Result<WIPICWord> {
    tracing::debug!("MC_mdaGetVolume()");

    Ok(context.system().audio().volume() as _)
}

pub async fn set_volume(context: &mut dyn WIPICContext, volume: i32) -> Result<()> {
    tracing::debug!("MC_mdaSetVolume({volume})");

    context.system().audio().set_volume(volume.clamp(0, 100) as _);

    Ok(())
}

// Whichever category is asked for, an app starts from the device volume.
pub async fn get_default_volume(context: &mut dyn WIPICContext, category: WIPICWord) -> Result<i32> {
    tracing::debug!("OEMC_mdaGetDefaultVolume({category:#x})");

    Ok(context.system().audio().volume() as _)
}

pub async fn play(context: &mut dyn WIPICContext, ptr_clip: WIPICWord, repeat: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_mdaPlay({ptr_clip:#x}, {repeat})");

    if find_clip_link(context, ptr_clip)?.is_none() {
        return Err(WIPICError::Invalid.into());
    }

    let clip: MdaClip = read_generic(context, ptr_clip)?;
    if clip.handle == NO_AUDIO_HANDLE {
        return Ok(0);
    }

    let result = context.system().audio().play(clip.handle, repeat != 0);

    if let Err(x) = result {
        tracing::error!("Failed to load audio: {x:?}");
    }

    Ok(0)
}

pub async fn clip_alloc_player(_context: &mut dyn WIPICContext, clip: WIPICWord, param: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaClipAllocPlayer({clip:#x}, {param:#x})");

    Ok(0)
}

pub async fn clip_free_player(_context: &mut dyn WIPICContext, clip: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaClipFreePlayer({clip:#x})");

    Ok(0)
}

pub async fn vibrator(context: &mut dyn WIPICContext, level: i32, timeout: i32) -> Result<WIPICWord> {
    tracing::debug!("MC_mdaVibrator({level}, {timeout})");

    let duration_ms = timeout.max(0) as u64;
    let intensity = (level.clamp(0, 10) * 10) as u8;
    context.system().platform().vibrate(duration_ms, intensity);

    Ok(0)
}

pub async fn set_mute_state(_context: &mut dyn WIPICContext, source: i32, b_mute: i32) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaSetMuteState({source:#x}, {b_mute})");

    Ok(0)
}

pub async fn pause(_context: &mut dyn WIPICContext, clip: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaPause({clip:#x})");

    Ok(0)
}

pub async fn resume(_context: &mut dyn WIPICContext, clip: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaResume({clip:#x})");

    Ok(0)
}

pub async fn stop(context: &mut dyn WIPICContext, ptr_clip: WIPICWord) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_mdaStop({ptr_clip:#x})");

    if find_clip_link(context, ptr_clip)?.is_none() {
        return Err(WIPICError::Invalid.into());
    }

    let clip: MdaClip = read_generic(context, ptr_clip)?;

    let system = context.system();

    system.audio().stop(clip.handle);

    Ok(0)
}

pub async fn record(_context: &mut dyn WIPICContext, clip: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaRecord({clip:#x})");

    Ok(0)
}

pub async fn unk7(_context: &mut dyn WIPICContext, clip: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaUnk7({clip:#x})");

    Ok(0)
}

pub async fn unk17(_context: &mut dyn WIPICContext, clip: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaUnk17({clip:#x})");

    Ok(0)
}

pub async fn unk18(_context: &mut dyn WIPICContext, clip: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub MC_mdaUnk18({clip:#x})");

    Ok(0)
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use test_utils::TestPlatform;
    use wipi_types::wipic::WIPICError;

    use wie_backend::{DefaultTaskRunner, System};
    use wie_util::{ByteWrite, Result, read_generic};

    use crate::{
        WIPICContext,
        test_context::{TestContext, guest_result},
    };

    use super::{MdaClip, clip_create, clip_free, clip_put_data, play};

    #[futures_test::test]
    async fn empty_clip_creation_fails() -> Result<()> {
        let mut context = TestContext::new();
        assert_eq!(clip_create(&mut context, 0, 0, 0).await?, 0);
        Ok(())
    }

    #[futures_test::test]
    async fn clip_reloads_and_destruction_leave_no_orphaned_audio() -> Result<()> {
        let system = System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner);
        let mut context = TestContext::with_system(system.clone());
        let clip = clip_create(&mut context, 0, 1, 0).await?;
        let data = context.alloc_raw(2)?;
        context.write_bytes(data, b"ab")?;

        assert_eq!(guest_result(clip_put_data(&mut context, clip, data, 1).await), Ok(1));
        let first: MdaClip = read_generic(&context, clip)?;
        assert_eq!(guest_result(clip_put_data(&mut context, clip, data + 1, 1).await), Ok(1));
        let current: MdaClip = read_generic(&context, clip)?;
        assert!(
            current.handle == first.handle || system.audio().play(first.handle, false).is_err(),
            "The previous audio handle still resolves after replacement"
        );

        assert!(system.audio().play(current.handle, false).is_ok());
        system.audio().stop(current.handle);
        assert_eq!(guest_result(clip_free(&mut context, clip).await), Ok(0));
        assert!(system.audio().play(current.handle, false).is_err());
        Ok(())
    }

    #[futures_test::test]
    async fn released_clips_are_invalid() -> Result<()> {
        let mut context = TestContext::new();
        let first = clip_create(&mut context, 0, 1, 0).await?;
        let second = clip_create(&mut context, 0, 1, 0).await?;
        assert_eq!(guest_result(clip_free(&mut context, first).await), Ok(0));
        assert_eq!(guest_result(play(&mut context, first, 0).await), Err(WIPICError::Invalid));
        assert_eq!(guest_result(clip_free(&mut context, first).await), Err(WIPICError::Invalid));
        let third = clip_create(&mut context, 0, 1, 0).await?;
        assert_eq!(guest_result(clip_free(&mut context, third).await), Ok(0));
        assert_eq!(guest_result(clip_free(&mut context, second).await), Ok(0));
        Ok(())
    }
}
