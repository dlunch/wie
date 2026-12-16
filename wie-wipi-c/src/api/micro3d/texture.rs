use alloc::vec;

use bytemuck::{Pod, Zeroable};

use wie_backend::render::texture::Texture as RenderTexture;
use wie_micro3d::texture;
use wie_util::{Result, read_generic, write_generic};

use wipi_types::wipic::WIPICWord;

use super::{Block, free, load_stream};
use crate::context::WIPICContext;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct State {
    allocator: WIPICWord,
    bmp: Block,
}

// Apps reserve 0x58 bytes per Texture object. All-zero bytes are the empty state: apps finalize objects they never
// initialized.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct TextureObject {
    state: State,
    _reserved: [u8; 0x58 - size_of::<State>()],
}

/// Decodes the BMP held by the Texture object at `address`, if one is loaded.
pub fn decode(context: &dyn WIPICContext, address: WIPICWord) -> Result<Option<RenderTexture>> {
    let state: State = read_generic(context, address)?;
    if state.bmp.address == 0 {
        return Ok(None);
    }

    let mut bmp = vec![0; state.bmp.length as usize];
    context.read_bytes(state.bmp.address, &mut bmp)?;
    Ok(texture::decode(&bmp))
}

pub async fn initialize(context: &mut dyn WIPICContext, this: WIPICWord, allocator: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Texture_initialize({this:#x}, {allocator:#x})");

    let mut texture = TextureObject::zeroed();
    texture.state.allocator = allocator;
    write_generic(context, this, texture)
}

pub async fn finalize(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Texture_finalize({this:#x})");

    let state: State = read_generic(context, this)?;
    if state.bmp.address != 0 {
        free(context, state.allocator, state.bmp.address).await?;
    }
    write_generic(context, this, TextureObject::zeroed())
}

pub async fn load_bmp_data(context: &mut dyn WIPICContext, this: WIPICWord, stream: WIPICWord, texture_type: i32) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Texture_loadBmpData({this:#x}, {stream:#x}, {texture_type})");

    if texture_type != 0 {
        tracing::warn!("Unsupported texture type {texture_type}");
        return Ok(0);
    }

    let mut state: State = read_generic(context, this)?;
    let Some(bmp) = load_stream(context, state.allocator, stream).await? else {
        return Ok(0);
    };
    if state.bmp.address != 0 {
        free(context, state.allocator, state.bmp.address).await?;
    }
    state.bmp = bmp;
    write_generic(context, this, state)?;
    Ok(1)
}

pub async fn is_locked(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Texture_isLocked({this:#x})");

    Ok(0)
}
