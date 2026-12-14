use wie_util::Result;

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

pub async fn initialize(_context: &mut dyn WIPICContext, this: WIPICWord, allocator: WIPICWord) -> Result<()> {
    tracing::warn!("stub OEMC_Micro3D_ActTable_initialize({this:#x}, {allocator:#x})");

    Ok(())
}

pub async fn finalize(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::warn!("stub OEMC_Micro3D_ActTable_finalize({this:#x})");

    Ok(())
}

pub async fn load_mtra_data(_context: &mut dyn WIPICContext, this: WIPICWord, stream: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_ActTable_loadMtraData({this:#x}, {stream:#x})");

    Ok(1)
}

pub async fn get_num_frames(_context: &mut dyn WIPICContext, this: WIPICWord, action: i32) -> Result<i32> {
    tracing::warn!("stub OEMC_Micro3D_ActTable_getNumFrames({this:#x}, {action})");

    // One frame; frame counts are in 16.16 fixed point.
    Ok(1 << 16)
}

pub async fn is_locked(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_ActTable_isLocked({this:#x})");

    Ok(0)
}
