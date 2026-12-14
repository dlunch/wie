use wie_util::Result;

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

pub async fn initialize(_context: &mut dyn WIPICContext, this: WIPICWord, allocator: WIPICWord) -> Result<()> {
    tracing::warn!("stub OEMC_Micro3D_Figure_initialize({this:#x}, {allocator:#x})");

    Ok(())
}

pub async fn finalize(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::warn!("stub OEMC_Micro3D_Figure_finalize({this:#x})");

    Ok(())
}

pub async fn load_mbac_data(_context: &mut dyn WIPICContext, this: WIPICWord, stream: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_Figure_loadMbacData({this:#x}, {stream:#x})");

    Ok(1)
}

pub async fn set_posture(_context: &mut dyn WIPICContext, this: WIPICWord, act: WIPICWord, action: i32, frame: i32) -> Result<()> {
    tracing::warn!("stub OEMC_Micro3D_Figure_setPosture({this:#x}, {act:#x}, {action}, {frame})");

    Ok(())
}

pub async fn is_locked(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_Figure_isLocked({this:#x})");

    Ok(0)
}
