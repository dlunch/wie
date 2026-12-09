use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::{Context, Method, Object, allocate, sdk::SUCCESS, shell::Shell};

const PS_IDLE: u8 = 1;
const DIGITAL_SERVICE: u8 = 1 << 1;

// Handset builds use a one-byte PhoneState followed by unsigned-int bitfields.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TapiStatus {
    mobile_id: [u8; 16],
    state: u8,
    flags: u8,
    padding: [u8; 2],
}

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(core, Object { vt, refs: 1 })
}

pub const METHODS: &[Method] = methods![add_ref, release, set_mask, get_status, make_voice_call, extract_sms_text, get_caller_id];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITAPI_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("ITAPI_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<Object>() as u32)?;
    }
    Ok(refs)
}

stub!(set_mask, "INOTIFIER_SetMask", (this, mask));

async fn get_status(core: &mut ArmCore, ctx: &mut Context, this: u32, status: u32) -> Result<u32> {
    tracing::debug!("ITAPI_GetStatus({this:#x}, {status:#x})");
    let shell: Shell = read_generic(core, ctx.shell)?;
    write_generic(
        core,
        status,
        TapiStatus {
            mobile_id: shell.phone,
            state: PS_IDLE,
            flags: DIGITAL_SERVICE,
            padding: [0; 2],
        },
    )?;
    Ok(SUCCESS)
}

stub!(make_voice_call, "ITAPI_MakeVoiceCall", (this, number, return_class), 0);

stub!(extract_sms_text, "ITAPI_ExtractSMSText", (this, message), 0);

stub!(get_caller_id, "ITAPI_GetCallerID", (this, buffer, size), 0);
