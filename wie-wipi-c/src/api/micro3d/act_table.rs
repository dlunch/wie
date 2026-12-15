use alloc::vec;

use bytemuck::{Pod, Zeroable};

use wie_micro3d::mtra::{Animation, Frame};
use wie_util::{Result, read_generic, write_generic};

use wipi_types::wipic::WIPICWord;

use super::{Block, free, load_stream};
use crate::context::WIPICContext;

// Apps reserve 0x28 bytes per ActTable object.
const ACT_TABLE_SIZE: usize = 0x28;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct State {
    allocator: WIPICWord,
    mtra: Block,
}

// All-zero bytes are the empty state: apps finalize objects they never initialized.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct ActTableObject {
    state: State,
    _reserved: [u8; ACT_TABLE_SIZE - size_of::<State>()],
}

const _: () = assert!(size_of::<ActTableObject>() == ACT_TABLE_SIZE);

/// Parses the MTRA held by the ActTable object at `address`, if one is loaded.
pub fn decode(context: &dyn WIPICContext, address: WIPICWord) -> Result<Option<Animation>> {
    let state: State = read_generic(context, address)?;
    if state.mtra.address == 0 {
        return Ok(None);
    }

    let mut mtra = vec![0; state.mtra.length as usize];
    context.read_bytes(state.mtra.address, &mut mtra)?;
    Ok(Animation::parse(&mtra))
}

pub async fn initialize(context: &mut dyn WIPICContext, this: WIPICWord, allocator: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_ActTable_initialize({this:#x}, {allocator:#x})");

    let mut act_table = ActTableObject::zeroed();
    act_table.state.allocator = allocator;
    write_generic(context, this, act_table)
}

pub async fn finalize(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_ActTable_finalize({this:#x})");

    let state: State = read_generic(context, this)?;
    if state.mtra.address != 0 {
        free(context, state.allocator, state.mtra.address).await?;
    }
    write_generic(context, this, ActTableObject::zeroed())
}

pub async fn load_mtra_data(context: &mut dyn WIPICContext, this: WIPICWord, stream: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_ActTable_loadMtraData({this:#x}, {stream:#x})");

    let mut state: State = read_generic(context, this)?;
    let Some(mtra) = load_stream(context, state.allocator, stream).await? else {
        return Ok(0);
    };
    // A reload replaces the previous animation.
    if state.mtra.address != 0 {
        free(context, state.allocator, state.mtra.address).await?;
    }
    state.mtra = mtra;
    write_generic(context, this, state)?;
    Ok(1)
}

pub async fn get_num_frames(context: &mut dyn WIPICContext, this: WIPICWord, action: i32) -> Result<i32> {
    tracing::debug!("OEMC_Micro3D_ActTable_getNumFrames({this:#x}, {action})");

    let Some(animation) = decode(context, this)? else {
        return Ok(0);
    };
    let Some(action) = usize::try_from(action).ok().and_then(|action| animation.actions.get(action)) else {
        return Ok(0);
    };
    Ok(Frame::new(action.frame_count).0)
}

pub async fn is_locked(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_ActTable_isLocked({this:#x})");

    Ok(0)
}
