use alloc::{vec, vec::Vec};

use bytemuck::{Pod, Zeroable};
use glam::DAffine3;

use wie_micro3d::{mbac::Model, mtra::Frame, pose::pose};
use wie_util::{Result, read_generic, write_generic};

use wipi_types::wipic::WIPICWord;

use super::{Block, act_table, free, load_stream};
use crate::context::WIPICContext;

// Apps reserve 0xf0 bytes per Figure object.
const FIGURE_SIZE: usize = 0xf0;

// The last setPosture arguments; the figure is posed when drawn.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Posture {
    // Guest address of the ActTable object, 0 for the bind pose.
    act_table: WIPICWord,
    action: i32,
    frame: Frame,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct State {
    allocator: WIPICWord,
    mbac: Block,
    posture: Posture,
}

// All-zero bytes are the empty state: apps finalize objects they never initialized.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct FigureObject {
    state: State,
    _reserved: [u8; FIGURE_SIZE - size_of::<State>()],
}

const _: () = assert!(size_of::<FigureObject>() == FIGURE_SIZE);

/// Parses the MBAC held by the Figure object at `address` and poses it, if a model is loaded.
pub fn decode(context: &dyn WIPICContext, address: WIPICWord) -> Result<Option<(Model, Vec<DAffine3>)>> {
    let state: State = read_generic(context, address)?;
    if state.mbac.address == 0 {
        return Ok(None);
    }

    let mut mbac = vec![0; state.mbac.length as usize];
    context.read_bytes(state.mbac.address, &mut mbac)?;
    let Some(model) = Model::parse(&mbac) else {
        return Ok(None);
    };
    let Posture { act_table, action, frame } = state.posture;
    let animation = if act_table != 0 { act_table::decode(context, act_table)? } else { None };
    let action = animation
        .as_ref()
        .and_then(|animation| usize::try_from(action).ok().and_then(|action| animation.actions.get(action)));
    let posture = pose(&model.bones, action, frame);
    Ok(Some((model, posture)))
}

pub async fn initialize(context: &mut dyn WIPICContext, this: WIPICWord, allocator: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Figure_initialize({this:#x}, {allocator:#x})");

    let mut figure = FigureObject::zeroed();
    figure.state.allocator = allocator;
    write_generic(context, this, figure)
}

pub async fn finalize(context: &mut dyn WIPICContext, this: WIPICWord) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Figure_finalize({this:#x})");

    let state: State = read_generic(context, this)?;
    if state.mbac.address != 0 {
        free(context, state.allocator, state.mbac.address).await?;
    }
    write_generic(context, this, FigureObject::zeroed())
}

pub async fn load_mbac_data(context: &mut dyn WIPICContext, this: WIPICWord, stream: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Figure_loadMbacData({this:#x}, {stream:#x})");

    let mut state: State = read_generic(context, this)?;
    let Some(mbac) = load_stream(context, state.allocator, stream).await? else {
        return Ok(0);
    };
    // A reload replaces the previous model.
    if state.mbac.address != 0 {
        free(context, state.allocator, state.mbac.address).await?;
    }
    state.mbac = mbac;
    write_generic(context, this, state)?;
    Ok(1)
}

pub async fn set_posture(context: &mut dyn WIPICContext, this: WIPICWord, act: WIPICWord, action: i32, frame: i32) -> Result<()> {
    tracing::debug!("OEMC_Micro3D_Figure_setPosture({this:#x}, {act:#x}, {action}, {frame:#x})");

    let mut state: State = read_generic(context, this)?;
    state.posture = Posture {
        act_table: act,
        action,
        frame: Frame(frame),
    };
    write_generic(context, this, state)
}

pub async fn is_locked(_context: &mut dyn WIPICContext, this: WIPICWord) -> Result<WIPICWord> {
    tracing::debug!("OEMC_Micro3D_Figure_isLocked({this:#x})");

    Ok(0)
}
