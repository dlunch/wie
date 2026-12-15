use alloc::vec;

use bytemuck::{Pod, Zeroable};

use wie_backend::render::texture::Texture as RenderTexture;
use wie_micro3d::texture;
use wie_util::{Result, read_generic, write_generic};

use wipi_types::wipic::WIPICWord;

use super::{IIstreamVtbl, Interface, alloc, free};
use crate::context::WIPICContext;

// Apps reserve 0x58 bytes per Texture object.
const TEXTURE_SIZE: usize = 0x58;

const BMP_MAGIC: u16 = 0x4d42;

// The start of a BMP file: "BM" and the file size (bfSize).
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C, packed)]
struct BmpStart {
    magic: u16,
    length: u32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct State {
    allocator: WIPICWord,
    // A block from `allocator` holding the BMP file.
    bmp: WIPICWord,
    bmp_length: WIPICWord,
}

// All-zero bytes are the empty state: apps finalize objects they never initialized.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct TextureObject {
    state: State,
    _reserved: [u8; TEXTURE_SIZE - size_of::<State>()],
}

const _: () = assert!(size_of::<TextureObject>() == TEXTURE_SIZE);

/// Decodes the BMP held by the Texture object at `address`, if one is loaded.
pub fn decode(context: &dyn WIPICContext, address: WIPICWord) -> Result<Option<RenderTexture>> {
    let state: State = read_generic(context, address)?;
    if state.bmp == 0 {
        return Ok(None);
    }

    let mut bmp = vec![0; state.bmp_length as usize];
    context.read_bytes(state.bmp, &mut bmp)?;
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
    if state.bmp != 0 {
        free(context, state.allocator, state.bmp).await?;
    }
    write_generic(context, this, TextureObject::zeroed())
}

pub async fn load_bmp_data(context: &mut dyn WIPICContext, this: WIPICWord, stream: WIPICWord, texture_type: i32) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Texture_loadBmpData({this:#x}, {stream:#x}, {texture_type})");

    if texture_type != 0 {
        tracing::warn!("Unsupported texture type {texture_type}");
        return Ok(0);
    }

    // The app frees the stream's buffer after this call, so the whole file is copied now; the BMP header gives
    // its length.
    let interface: Interface = read_generic(context, stream)?;
    let vtbl: IIstreamVtbl = read_generic(context, interface.vtbl)?;
    let magic = context.call_function(vtbl.read_sint16, &[stream]).await? as u16;
    let length = context.call_function(vtbl.read_sint32, &[stream]).await?;
    let start_size = size_of::<BmpStart>() as u32;
    if magic != BMP_MAGIC || length < start_size {
        tracing::warn!("Not a BMP stream: {magic:#x}, {length}");
        return Ok(0);
    }

    let mut state: State = read_generic(context, this)?;
    let bmp = alloc(context, state.allocator, length).await?;
    if bmp == 0 {
        return Ok(0);
    }
    write_generic(context, bmp, BmpStart { magic, length })?;
    context
        .call_function(vtbl.read_bytes, &[stream, bmp + start_size, length - start_size])
        .await?;
    if context.call_function(vtbl.fail, &[stream]).await? != 0 {
        tracing::warn!("BMP stream shorter than {length} bytes");
        free(context, state.allocator, bmp).await?;
        return Ok(0);
    }

    // A reload replaces the previous image.
    if state.bmp != 0 {
        free(context, state.allocator, state.bmp).await?;
    }
    state.bmp = bmp;
    state.bmp_length = length;
    write_generic(context, this, state)?;
    Ok(1)
}

pub async fn is_locked(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Texture_isLocked({this:#x})");

    Ok(0)
}
