use wie_util::Result;

use wipi_types::wipic::WIPICWord;

use crate::context::WIPICContext;

pub async fn initialize(_context: &mut dyn WIPICContext, this: WIPICWord, allocator: WIPICWord) -> Result<()> {
    tracing::warn!("stub OEMC_Micro3D_Texture_initialize({this:#x}, {allocator:#x})");

    Ok(())
}

pub async fn finalize(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::warn!("stub OEMC_Micro3D_Texture_finalize({this:#x})");

    Ok(())
}

pub async fn load_bmp_data(_context: &mut dyn WIPICContext, this: WIPICWord, stream: WIPICWord, texture_type: i32) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_Texture_loadBmpData({this:#x}, {stream:#x}, {texture_type})");

    Ok(1)
}

pub async fn is_locked(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::warn!("stub OEMC_Micro3D_Texture_isLocked({this:#x})");

    Ok(0)
}
