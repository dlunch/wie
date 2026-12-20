use alloc::{format, string::String, vec::Vec};

use encoding_rs::EUC_KR;
use jiff::{Timestamp, civil::DateTime, tz::Offset};

use wie_backend::{DEFAULT_PHONE_NUMBER, Instant, Options, System};
use wie_util::{Result, WieError};

use super::{
    Context,
    memory::{cells, set_string, string},
};

// The SDK controller supplies this script login in its default Emulator.ini.
const SCRIPT_LOGIN: &[u8] = b"Sinji";

/// Handset identity and the script's tick counters.
pub struct Device {
    phone_number: String,
    lcd_class: i32,
    ticks: [Option<Instant>; 10],
}

impl Device {
    pub fn new(options: Options, lcd_class: i32) -> Self {
        Self {
            phone_number: options.phone_number.unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into()),
            lcd_class,
            ticks: [None; 10],
        }
    }
}

pub async fn exit(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("Exit()");

    context.events.exit();
    Ok(())
}

pub async fn back_to_browser(context: &mut Context<'_>, url: i32) -> Result<()> {
    tracing::debug!("BackToBrowser({url})");

    context.events.exit();
    Ok(())
}

pub async fn get_sys_user_id(context: &mut Context<'_>, user_id: i32) -> Result<i32> {
    tracing::debug!("GetSysUserID({user_id})");

    set_string(&context.library.heap, context.vm, user_id, SCRIPT_LOGIN)?;
    // GNEX always reports zero. In GVM the receiver role only applies to an incoming PTP session.
    Ok(0)
}

pub async fn get_sys_min(context: &mut Context<'_>, number: i32) -> Result<()> {
    tracing::debug!("GetSysMin({number})");

    let library = &*context.library;
    set_string(&library.heap, context.vm, number, library.device.phone_number.as_bytes())
}

pub async fn get_sys_mdn(context: &mut Context<'_>, number: i32) -> Result<()> {
    tracing::debug!("GetSysMdn({number})");

    let library = &*context.library;
    set_string(&library.heap, context.vm, number, library.device.phone_number.as_bytes())
}

pub async fn get_sys_info(context: &mut Context<'_>, key: i32, value: i32) -> Result<i32> {
    tracing::debug!("GetSysInfo({key}, {value})");

    let info = match string(context.vm, key)? {
        b"PLATFORM" => b"EMUL".as_slice(),
        b"VODEX" => b"Not Support".as_slice(),
        _ => return Ok(0),
    };
    set_string(&context.library.heap, context.vm, value, info)?;
    Ok(1)
}

pub async fn get_hw_config(context: &mut Context<'_>, config: i32) -> Result<()> {
    tracing::debug!("GetHwConfig({config})");

    let slots = cells(context.vm, config, 4)?;
    // SKT, true-color LCD, buzzer, MA2, MIDI, MA3 and MA5.
    context.vm.cells[slots].copy_from_slice(&[1 << context.library.device.lcd_class, 8, 1 | 4 | 16 | 32 | 64, 1]);
    Ok(())
}

pub async fn get_vm_info(_context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetVMInfo()");

    Ok(1) // Multi-channel sound.
}

pub async fn get_date(context: &mut Context<'_>, date: i32) -> Result<()> {
    tracing::debug!("GetDate({date})");

    let now = handset_time(context.system)?;
    let values = [
        now.year().into(),
        now.month().into(),
        now.day().into(),
        now.weekday().to_sunday_zero_offset().into(),
    ];
    let slots = cells(context.vm, date, values.len())?;
    context.vm.cells[slots].copy_from_slice(&values);
    Ok(())
}

pub async fn get_time(context: &mut Context<'_>, time: i32) -> Result<()> {
    tracing::debug!("GetTime({time})");

    let now = handset_time(context.system)?;
    let values = [now.hour().into(), now.minute().into(), now.second().into(), now.millisecond().into()];
    let slots = cells(context.vm, time, values.len())?;
    context.vm.cells[slots].copy_from_slice(&values);
    Ok(())
}

fn handset_time(system: &System) -> Result<DateTime> {
    let timestamp = Timestamp::from_millisecond(system.platform().now().raw() as i64)
        .map_err(|e| WieError::FatalError(format!("Invalid handset timestamp: {e}")))?;
    // The emulated SK Telecom handset uses Korean standard time.
    Ok(Offset::constant(9).to_datetime(timestamp))
}

pub async fn get_tick(context: &mut Context<'_>, tick: i32) -> Result<i32> {
    tracing::debug!("GetTick({tick})");

    let Some(origin) = context.library.device.ticks.get(tick as usize) else {
        return Ok(0);
    };
    Ok(origin.map_or(0, |origin| (context.system.platform().now() - origin) as i32))
}

pub async fn reset_tick(context: &mut Context<'_>, tick: i32) -> Result<()> {
    tracing::debug!("ResetTick({tick})");

    if let Some(origin) = context.library.device.ticks.get_mut(tick as usize) {
        *origin = Some(context.system.platform().now());
    }
    Ok(())
}

pub async fn set_timer(context: &mut Context<'_>, period: i32, repeat: i32) -> Result<()> {
    tracing::debug!("SetTimer({period}, {repeat})");

    context.events.timer(0, period, repeat != 0, context.system.platform().now());
    Ok(())
}

pub async fn set_timer1(context: &mut Context<'_>, period: i32, repeat: i32) -> Result<()> {
    tracing::debug!("SetTimer1({period}, {repeat})");

    context.events.timer(1, period, repeat != 0, context.system.platform().now());
    Ok(())
}

pub async fn set_timer2(context: &mut Context<'_>, period: i32, repeat: i32) -> Result<()> {
    tracing::debug!("SetTimer2({period}, {repeat})");

    context.events.timer(2, period, repeat != 0, context.system.platform().now());
    Ok(())
}

pub async fn reset_timer(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("ResetTimer()");

    context.events.timer(0, 0, false, context.system.platform().now());
    Ok(())
}

pub async fn reset_timer1(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("ResetTimer1()");

    context.events.timer(1, 0, false, context.system.platform().now());
    Ok(())
}

pub async fn reset_timer2(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("ResetTimer2()");

    context.events.timer(2, 0, false, context.system.platform().now());
    Ok(())
}

pub async fn str_input(context: &mut Context<'_>, title: i32, text: i32) -> Result<()> {
    tracing::debug!("StrInput({title}, {text})");

    input_text(context, text, 32, false).await
}

pub async fn str_input2(context: &mut Context<'_>, title: i32, text: i32, limit: i32, digits_only: i32) -> Result<()> {
    tracing::debug!("StrInput2({title}, {text}, {limit}, {digits_only})");

    input_text(context, text, limit.max(0) as usize, digits_only != 0).await
}

/// Asks the host for text, stores up to `limit` EUC-KR bytes of it in `text` and reports completion to the script.
async fn input_text(context: &mut Context<'_>, text: i32, limit: usize, digits_only: bool) -> Result<()> {
    let initial = EUC_KR.decode_without_bom_handling(string(context.vm, text)?).0;
    if let Some(input) = context.system.platform().text_input(&initial).await {
        let mut entered = Vec::new();
        for ch in input.chars() {
            if digits_only && !ch.is_ascii_digit() {
                continue;
            }
            let mut utf8 = [0; 4];
            let (encoded, _, errors) = EUC_KR.encode(ch.encode_utf8(&mut utf8));
            if errors {
                continue;
            }
            if entered.len() + encoded.len() > limit {
                break;
            }
            entered.extend_from_slice(&encoded);
        }
        set_string(&context.library.heap, context.vm, text, &entered)?;
    }
    context.events.result(2, 0);
    Ok(())
}

pub async fn get_volume(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetVolume()");

    Ok(i32::from(context.system.audio().volume()) / 10)
}

pub async fn set_volume(context: &mut Context<'_>, volume: i32) -> Result<()> {
    tracing::debug!("SetVolume({volume})");

    context.system.audio().set_volume((volume.clamp(0, 10) * 10) as u8);
    Ok(())
}

pub async fn start_vib(context: &mut Context<'_>, seconds: i32) -> Result<()> {
    tracing::debug!("StartVib({seconds})");

    context.system.platform().vibrate(seconds.max(0) as u64 * 1000, 100);
    Ok(())
}

pub async fn stop_vib(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("StopVib()");

    context.system.platform().vibrate(0, 0);
    Ok(())
}

pub async fn gnex_vibrator(context: &mut Context<'_>, level: i32, duration: i32) -> Result<i32> {
    tracing::debug!("GNEX_Vibrator({level}, {duration})");

    let level = level.clamp(0, 100) as u8;
    context
        .system
        .platform()
        .vibrate(if level == 0 { 0 } else { duration.max(0) as u64 }, level);
    Ok(1)
}
