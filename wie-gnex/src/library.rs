mod abi;
mod files;
mod graphics;
mod math;
mod memory;
mod sound;

use alloc::{collections::BTreeMap, format, string::String};

use encoding_rs::EUC_KR;
use jiff::{Timestamp, tz::Offset};

use wie_backend::{DEFAULT_PHONE_NUMBER, Instant, Options, System};
use wie_util::{Result, WieError};

use self::{
    abi::{Function, StubFn, SystemFn},
    files::Files,
    graphics::Graphics,
    memory::{cells, string},
    sound::Sound,
};
use crate::{emulator::Events, vm::Vm};

// FreeMemSize is identical across the SDK handset profiles.
const HEAP_BYTES: usize = 0x0f0000;

// The SDK controller supplies this script login in its default Emulator.ini.
const SCRIPT_LOGIN: &[u8] = b"Sinji";

pub struct Library {
    pub graphics: Graphics,
    phone_number: String,
    lcd_class: i32,
    ticks: [Option<Instant>; 10],
    files: Files,
    sound: Sound,
    heap_start: Option<usize>,
    allocations: BTreeMap<usize, usize>,
}

impl Library {
    pub fn new(width: u32, height: u32, options: Options, lcd_class: i32) -> Self {
        Self {
            graphics: Graphics::new(width, height),
            phone_number: options.phone_number.unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into()),
            lcd_class,
            ticks: [None; 10],
            files: Files::default(),
            sound: Sound::default(),
            heap_start: None,
            allocations: BTreeMap::new(),
        }
    }

    pub async fn call(&mut self, number: u32, vm: &mut Vm, system: &System, events: &Events) -> Result<bool> {
        let (function, count, returns) = abi::lookup(vm.gnex, number)
            .ok_or_else(|| WieError::Unimplemented(format!("{} library number {number}", if vm.gnex { "GNEX" } else { "GVM" })))?;
        let start = vm
            .stack
            .len()
            .checked_sub(count)
            .ok_or_else(|| WieError::FatalError(format!("{function} requires {count} stack arguments")))?;
        let mut args = [0; 9];
        args[..count].copy_from_slice(&vm.stack[start..]);
        vm.stack.truncate(start);
        let a = &args[..count];
        if matches!(function, Function::Stub(_)) {
            tracing::warn!("stub {function}({a:?})");
        } else {
            tracing::debug!("{function}({a:?})");
        }
        let result = match function {
            Function::Graphics(op) => self.graphics.call(op, a, vm, system)?,
            Function::Files(op) => match self.files.call(op, a, vm, system).await {
                Ok(value) => value,
                Err(WieError::Storage(error)) => {
                    tracing::debug!("{function} storage failure: {error:?}");
                    -1
                }
                Err(error) => return Err(error),
            },
            Function::Math(op) => math::call(op, a, vm, system)?,
            Function::Memory(op) => self.memory(op, a, vm)?,
            Function::System(op) => self.system(op, a, vm, system, events).await?,
            Function::Sound(op) => {
                self.sound.call(op, a, vm, system, events)?;
                0
            }
            Function::Stub(op) => match op {
                StubFn::BackToBrowser => {
                    events.exit();
                    0
                }
                StubFn::NetConnect | StubFn::NetReconnect => {
                    events.result(0, 0);
                    0
                }
                StubFn::NetDisconnect => {
                    events.result(10, 0);
                    0
                }
                StubFn::NetSend => {
                    vm.cells[vm.symbols[0]] = 0;
                    0
                }
                StubFn::NetState => 1,
                StubFn::CHCheckUsing
                | StubFn::CHGetCount
                | StubFn::CHGetRecord
                | StubFn::ComClose
                | StubFn::ComConfig
                | StubFn::ComOpen
                | StubFn::ComReadInt
                | StubFn::ComReadMedia
                | StubFn::ComWriteInt
                | StubFn::ComWriteMedia
                | StubFn::ExtApiType1
                | StubFn::ExtApiType2
                | StubFn::ExtApiType3
                | StubFn::ExtApiType4
                | StubFn::ExtApiType5
                | StubFn::ExtApiType6
                | StubFn::ExtApiType7
                | StubFn::ExtQueryFeature
                | StubFn::FileGetInfo
                | StubFn::GNEX_HttpConnect
                | StubFn::GNEX_HttpDisconnect
                | StubFn::GNEX_HttpGetBodyDataLen
                | StubFn::GNEX_HttpGetReadBodyData
                | StubFn::GNEX_HttpOpen
                | StubFn::GNEX_HttpRequest
                | StubFn::GNEX_HttpResponse
                | StubFn::GetImage
                | StubFn::GetNextImage
                | StubFn::GetSISFrame
                | StubFn::ImageDeleteData
                | StubFn::ImageGetCount
                | StubFn::ImageGetData
                | StubFn::ImageGetFormat
                | StubFn::ImageGetName
                | StubFn::ImageGetPictureMate
                | StubFn::ImageGetSize
                | StubFn::ImageRegPictureMate
                | StubFn::ImageWriteData
                | StubFn::InitSIS
                | StubFn::MelodyDeleteData
                | StubFn::MelodyGetCount
                | StubFn::MelodyGetData
                | StubFn::MelodyGetFormat
                | StubFn::MelodyGetName
                | StubFn::MelodyGetSize
                | StubFn::MelodyWriteData
                | StubFn::PBCheckUsing
                | StubFn::PBDeleteData
                | StubFn::PBGetCount
                | StubFn::PBGetData
                | StubFn::PBSetData
                | StubFn::RegScreen
                | StubFn::ReleaseImage
                | StubFn::SMSCheckUsing
                | StubFn::SMSDeleteData
                | StubFn::SMSGetCount
                | StubFn::SMSReadReceivedData
                | StubFn::SMSReadSentData
                | StubFn::SetSystemOperation
                | StubFn::SockClose
                | StubFn::SockClosePPP
                | StubFn::SockConnect
                | StubFn::SockOpen
                | StubFn::SockRecvFromInt
                | StubFn::SockRecvFromMedia
                | StubFn::SockRecvInt
                | StubFn::SockRecvMedia
                | StubFn::SockSendInt
                | StubFn::SockSendMedia
                | StubFn::SockSendToInt
                | StubFn::SockSendToMedia
                | StubFn::TLSAddCipherSuite
                | StubFn::TLSClearCipherSuite
                | StubFn::TLSConnect
                | StubFn::TLSContinue
                | StubFn::TLSInstallCert
                | StubFn::TLSNew
                | StubFn::TLSRead
                | StubFn::TLSRemoveCertAll
                | StubFn::TLSShutdown
                | StubFn::TLSWrite => -1,
                StubFn::CAMGetFormat
                | StubFn::CAMGetFormatCount
                | StubFn::CAMGetPosition
                | StubFn::CAMGetResolution
                | StubFn::CAMGetResolutionCount
                | StubFn::CAMGetSupportFormat
                | StubFn::CAMGetSupportResolution
                | StubFn::CAMPowerOFF
                | StubFn::CAMPowerON
                | StubFn::CAMSetFormat
                | StubFn::CAMSetPosition
                | StubFn::CAMSetResolution
                | StubFn::CAMSnapShot
                | StubFn::CAMStatus
                | StubFn::CAMWriteImage
                | StubFn::PhotoDeleteData
                | StubFn::PhotoGetCount
                | StubFn::PhotoGetData
                | StubFn::PhotoGetFormat
                | StubFn::PhotoGetName
                | StubFn::PhotoGetSize
                | StubFn::PhotoRegPictureMate
                | StubFn::PlayVOD
                | StubFn::VODDeleteData
                | StubFn::VODGetCount
                | StubFn::VODGetData
                | StubFn::VODGetFormat
                | StubFn::VODGetFreeSpace
                | StubFn::VODGetInfo
                | StubFn::VODGetName
                | StubFn::VODGetPictureMate
                | StubFn::VODGetPosition
                | StubFn::VODGetSize
                | StubFn::VODPause
                | StubFn::VODPlayBuffer
                | StubFn::VODPlayFile
                | StubFn::VODPlayResource
                | StubFn::VODPlayURL
                | StubFn::VODRecord
                | StubFn::VODRegPictureMate
                | StubFn::VODResume
                | StubFn::VODSeek
                | StubFn::VODSetPosition
                | StubFn::VODStop
                | StubFn::VODWriteData
                | StubFn::VibeCloseDevice
                | StubFn::VibeCreateStreamingEffect
                | StubFn::VibeDeleteIVTFile
                | StubFn::VibeDestroyStreamingEffect
                | StubFn::VibeGetDeviceCapabilityBool
                | StubFn::VibeGetDeviceCapabilityInt32
                | StubFn::VibeGetDeviceCapabilityString
                | StubFn::VibeGetDeviceCount
                | StubFn::VibeGetDevicePropertyBool
                | StubFn::VibeGetDevicePropertyInt32
                | StubFn::VibeGetDevicePropertyString
                | StubFn::VibeGetDeviceState
                | StubFn::VibeGetEffectState
                | StubFn::VibeGetIVTEffectCount
                | StubFn::VibeGetIVTEffectDuration
                | StubFn::VibeGetIVTEffectIndexFromName
                | StubFn::VibeGetIVTEffectName
                | StubFn::VibeGetIVTEffectType
                | StubFn::VibeGetIVTMagSweepEffectDefinition
                | StubFn::VibeGetIVTPeriodicEffectDefinition
                | StubFn::VibeModifyPlayingMagSweepEffect
                | StubFn::VibeModifyPlayingPeriodicEffect
                | StubFn::VibeOpenDevice
                | StubFn::VibePausePlayingEffect
                | StubFn::VibePlayIVTEffect
                | StubFn::VibePlayIVTEffectRepeat
                | StubFn::VibePlayMagSweepEffect
                | StubFn::VibePlayPeriodicEffect
                | StubFn::VibePlayStreamingSample
                | StubFn::VibeResumePausedEffect
                | StubFn::VibeSaveIVTFile
                | StubFn::VibeSetDevicePropertyBool
                | StubFn::VibeSetDevicePropertyInt32
                | StubFn::VibeSetDevicePropertyString
                | StubFn::VibeStopAllPlayingEffects
                | StubFn::VibeStopPlayingEffect
                | StubFn::VibeTerminate => -2,
                StubFn::VibeInitialize => -10,
                _ => 0,
            },
        };
        if returns {
            vm.stack.push(if vm.gnex { result } else { result as i16 as i32 });
        }
        Ok(matches!(
            function,
            Function::System(SystemFn::Exit | SystemFn::StrInput | SystemFn::StrInput2) | Function::Stub(StubFn::BackToBrowser)
        ))
    }

    async fn system(&mut self, op: SystemFn, a: &[i32], vm: &mut Vm, system: &System, events: &Events) -> Result<i32> {
        use SystemFn::*;

        match op {
            Exit => events.exit(),
            GetSysUserID => {
                self.set_string(vm, a[0], SCRIPT_LOGIN)?;
                // GNEX always reports zero. In GVM the receiver role only applies to an incoming PTP session.
                return Ok(0);
            }
            GetHwConfig => {
                let slots = cells(vm, a[0], 4)?;
                // SKT, true-color LCD, buzzer, MA2, MIDI, MA3 and MA5.
                vm.cells[slots].copy_from_slice(&[1 << self.lcd_class, 8, 1 | 4 | 16 | 32 | 64, 1]);
            }
            GetDate | GetTime => {
                let timestamp = Timestamp::from_millisecond(system.platform().now().raw() as i64)
                    .map_err(|e| WieError::FatalError(format!("Invalid handset timestamp: {e}")))?;
                // The emulated SK Telecom handset uses Korean standard time.
                let date = Offset::constant(9).to_datetime(timestamp);
                let values = if op == GetDate {
                    [
                        date.year().into(),
                        date.month().into(),
                        date.day().into(),
                        date.weekday().to_sunday_zero_offset().into(),
                    ]
                } else {
                    [date.hour().into(), date.minute().into(), date.second().into(), date.millisecond().into()]
                };
                let slots = cells(vm, a[0], values.len())?;
                vm.cells[slots].copy_from_slice(&values);
            }
            GetTick | ResetTick => {
                let Some(tick) = self.ticks.get_mut(a[0] as usize) else { return Ok(0) };
                let now = system.platform().now();
                if op == ResetTick {
                    *tick = Some(now);
                } else {
                    return Ok(tick.map_or(0, |origin| (now - origin) as i32));
                }
            }
            GetSysMin | GetSysMdn => self.set_string(vm, a[0], self.phone_number.as_bytes())?,
            GetSysInfo => {
                let value = match string(vm, a[0])? {
                    b"PLATFORM" => b"EMUL".as_slice(),
                    b"VODEX" => b"Not Support".as_slice(),
                    _ => return Ok(0),
                };
                self.set_string(vm, a[1], value)?;
                return Ok(1);
            }
            StrInput | StrInput2 => {
                let initial = EUC_KR.decode_without_bom_handling(string(vm, a[1])?).0;
                if let Some(text) = system.platform().text_input(&initial).await {
                    let limit = if op == StrInput { 32 } else { a[2].max(0) as usize };
                    let mut entered = alloc::vec::Vec::new();
                    for ch in text.chars() {
                        if op == StrInput2 && a[3] != 0 && !ch.is_ascii_digit() {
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
                    self.set_string(vm, a[1], &entered)?;
                }
                events.result(2, 0);
            }
            SetTimer | SetTimer1 | SetTimer2 | ResetTimer | ResetTimer1 | ResetTimer2 => {
                let id = if matches!(op, SetTimer1 | ResetTimer1) {
                    1
                } else if matches!(op, SetTimer2 | ResetTimer2) {
                    2
                } else {
                    0
                };
                let (period, repeat) = if a.is_empty() { (0, false) } else { (a[0], a[1] != 0) };
                events.timer(id, period, repeat, system.platform().now());
            }
            GetFreeMemory | MallocInt => {
                let free = self.free_bytes(vm);
                if op == GetFreeMemory {
                    return Ok(free as i32);
                }
                let size = a[0];
                if size as usize > free / 4 {
                    return Ok(0);
                }
                if size <= 0 {
                    return Ok(0);
                }
                let mut start = *self.heap_start.get_or_insert(vm.cells.len());
                for (&base, &len) in &self.allocations {
                    if base - start >= size as usize {
                        break;
                    }
                    start = base + len;
                }
                let Some(end) = start.checked_add(size as usize).filter(|n| *n <= i32::MAX as usize) else {
                    return Ok(0);
                };
                if end > vm.cells.len() {
                    if vm.cells.try_reserve(end - vm.cells.len()).is_err() {
                        return Ok(0);
                    }
                    vm.cells.resize(end, 0);
                }
                vm.cells[start..end].fill(0);
                self.allocations.insert(start, size as usize);
                return Ok(start as i32);
            }
            FreeInt => {
                if self.allocations.remove(&(a[0] as usize)).is_none() {
                    return Ok(0);
                }
                let end = self.allocations.last_key_value().map(|(start, len)| start + len).or(self.heap_start);
                if let Some(end) = end {
                    vm.cells.truncate(end);
                }
                return Ok(1);
            }
            GetVMInfo => return Ok(1), // Multi-channel sound.
            GetVolume => return Ok(i32::from(system.audio().volume()) / 10),
            GNEX_Vibrator => {
                let level = a[0].clamp(0, 100) as u8;
                system.platform().vibrate(if level == 0 { 0 } else { a[1].max(0) as u64 }, level);
                return Ok(1);
            }
            SetVolume => system.audio().set_volume((a[0].clamp(0, 10) * 10) as u8),
            StartVib => system.platform().vibrate(a[0].max(0) as u64 * 1000, 100),
            StopVib => system.platform().vibrate(0, 0),
        }
        Ok(0)
    }
}
