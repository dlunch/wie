use core::mem::size_of;

use wie_core_arm::{Allocator, ArmCore};
use wie_util::Result;

use crate::{
    Context, Method, Object, allocate,
    sdk::{ECLASSNOTSUPPORT, EUNSUPPORTED},
};

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(core, Object { vt, refs: 1 })
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    query_interface,
    register_notify,
    set_media_parm,
    get_media_parm,
    play,
    record,
    stop,
    seek,
    pause,
    resume,
    get_total_time,
    get_state
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IMEDIA_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IMEDIA_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<Object>() as u32)?;
    }
    Ok(refs)
}

stub!(query_interface, "IMEDIA_QueryInterface", (this, id, out), ECLASSNOTSUPPORT);
stub!(register_notify, "IMEDIA_RegisterNotify", (this, callback, user), 0);
stub!(set_media_parm, "IMEDIA_SetMediaParm", (this, parm, first, second), EUNSUPPORTED);
stub!(get_media_parm, "IMEDIA_GetMediaParm", (this, parm, first, second), EUNSUPPORTED);
stub!(play, "IMEDIA_Play", (this), EUNSUPPORTED);
stub!(record, "IMEDIA_Record", (this), EUNSUPPORTED);
stub!(stop, "IMEDIA_Stop", (this), 0);
stub!(seek, "IMEDIA_Seek", (this, reference, time), EUNSUPPORTED);
stub!(pause, "IMEDIA_Pause", (this), EUNSUPPORTED);
stub!(resume, "IMEDIA_Resume", (this), EUNSUPPORTED);
stub!(get_total_time, "IMEDIA_GetTotalTime", (this), EUNSUPPORTED);
stub!(get_state, "IMEDIA_GetState", (this, changing), 0);
