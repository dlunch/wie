mod abi;
mod files;
mod graphics;
mod math;
mod memory;
mod sound;

use alloc::{collections::BTreeMap, format, string::String};

use encoding_rs::EUC_KR;
use time::OffsetDateTime;

use wie_backend::{Instant, System};
use wie_util::{Result, WieError};

use self::{
    files::Files,
    graphics::Graphics,
    memory::{cells, string},
    sound::Sound,
};
use crate::{emulator::Events, vm::Vm};

// FreeMemSize is identical across the SDK handset profiles.
const HEAP_BYTES: usize = 0x0f0000;

enum Service {
    Graphics,
    Files,
    Math,
    Memory,
    System,
    Stub,
}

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
    pub fn new(width: u32, height: u32, phone_number: String, lcd_class: i32) -> Self {
        Self {
            graphics: Graphics::new(width, height),
            phone_number,
            lcd_class,
            ticks: [None; 10],
            files: Files::default(),
            sound: Sound::default(),
            heap_start: None,
            allocations: BTreeMap::new(),
        }
    }

    pub async fn call(&mut self, number: u32, vm: &mut Vm, system: &System, events: &Events) -> Result<bool> {
        let (name, count, returns, service) = abi::lookup(vm.gnex, number)
            .ok_or_else(|| WieError::Unimplemented(format!("{} library number {number}", if vm.gnex { "GNEX" } else { "GVM" })))?;
        let start = vm
            .stack
            .len()
            .checked_sub(count)
            .ok_or_else(|| WieError::FatalError(format!("{name} requires {count} stack arguments")))?;
        let mut args = [0; 9];
        args[..count].copy_from_slice(&vm.stack[start..]);
        vm.stack.truncate(start);
        let a = &args[..count];
        if matches!(service, Service::Stub) {
            tracing::warn!("stub {name}({a:?})");
        } else {
            tracing::debug!("{name}({a:?})");
        }
        let result = match service {
            Service::Graphics => self.graphics.call(name, a, vm, system)?,
            Service::Files => match self.files.call(name, a, vm, system).await {
                Ok(value) => value,
                Err(WieError::Storage(error)) => {
                    tracing::debug!("{name} storage failure: {error:?}");
                    -1
                }
                Err(error) => return Err(error),
            },
            Service::Math => math::call(name, a, vm, system)?,
            Service::Memory => self.memory(name, a, vm)?,
            Service::System => self.system(name, a, vm, system, events).await?,
            Service::Stub => match name {
                "GetSysUserID" => {
                    self.set_string(vm, a[0], b"")?;
                    0
                }
                "BackToBrowser" => {
                    events.exit();
                    0
                }
                "NetConnect" => {
                    events.result(0, 0);
                    0
                }
                "NetDisconnect" => {
                    events.result(10, 0);
                    0
                }
                "NetSend" => {
                    vm.cells[vm.symbols[0]] = 0;
                    0
                }
                "NetState" => 1,
                "SockOpen" | "SockClose" | "SockConnect" | "SockRecvInt" | "SockRecvMedia" | "SockSendMedia" | "FileGetInfo"
                | "SetSystemOperation" => -1,
                _ => 0,
            },
        };
        if returns {
            vm.stack.push(if vm.gnex { result } else { result as i16 as i32 });
        }
        Ok(matches!(name, "Exit" | "BackToBrowser" | "StrInput" | "StrInput2"))
    }

    async fn system(&mut self, name: &str, a: &[i32], vm: &mut Vm, system: &System, events: &Events) -> Result<i32> {
        match name {
            "Exit" => events.exit(),
            "GetHwConfig" => {
                let slots = cells(vm, a[0], 4)?;
                // SKT, true-color LCD, buzzer, MA2, MIDI, MA3 and MA5.
                vm.cells[slots].copy_from_slice(&[1 << self.lcd_class, 8, 1 | 4 | 16 | 32 | 64, 1]);
            }
            "GetDate" | "GetTime" => {
                let instant = system.platform().now().raw();
                // The emulated SK Telecom handset uses Korean standard time.
                let date = OffsetDateTime::from_unix_timestamp_nanos((i128::from(instant) + 9 * 3_600_000) * 1_000_000)
                    .map_err(|_| WieError::FatalError("SGS date outside calendar range".into()))?;
                let values = if name == "GetDate" {
                    [
                        date.year(),
                        date.month() as i32,
                        i32::from(date.day()),
                        i32::from(date.weekday().number_days_from_sunday()),
                    ]
                } else {
                    [
                        i32::from(date.hour()),
                        i32::from(date.minute()),
                        i32::from(date.second()),
                        i32::from(date.millisecond()),
                    ]
                };
                let slots = cells(vm, a[0], values.len())?;
                vm.cells[slots].copy_from_slice(&values);
            }
            "GetTick" | "ResetTick" => {
                let Some(tick) = self.ticks.get_mut(a[0] as usize) else { return Ok(0) };
                let now = system.platform().now();
                if name == "ResetTick" {
                    *tick = Some(now);
                } else {
                    return Ok(tick.map_or(0, |origin| (now - origin) as i32));
                }
            }
            "GetSysMin" | "GetSysMdn" => self.set_string(vm, a[0], self.phone_number.as_bytes())?,
            "GetSysInfo" => {
                let value = match string(vm, a[0])? {
                    b"PLATFORM" => b"EMUL".as_slice(),
                    b"VODEX" => b"Not Support".as_slice(),
                    _ => return Ok(0),
                };
                self.set_string(vm, a[1], value)?;
                return Ok(1);
            }
            "StrInput" | "StrInput2" => {
                let initial = EUC_KR.decode_without_bom_handling(string(vm, a[1])?).0;
                if let Some(text) = system.platform().text_input(&initial).await {
                    let limit = if name == "StrInput" { 32 } else { a[2].max(0) as usize };
                    let mut entered = alloc::vec::Vec::new();
                    for ch in text.chars() {
                        if name == "StrInput2" && a[3] != 0 && !ch.is_ascii_digit() {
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
            "SetTimer" | "SetTimer1" | "SetTimer2" | "ResetTimer" | "ResetTimer1" | "ResetTimer2" => {
                let id = match name.as_bytes().last() {
                    Some(b'1') => 1,
                    Some(b'2') => 2,
                    _ => 0,
                };
                let (period, repeat) = if a.is_empty() { (0, false) } else { (a[0], a[1] != 0) };
                events.timer(id, period, repeat, system.platform().now());
            }
            "GetFreeMemory" | "MallocInt" => {
                let free = self.free_bytes(vm);
                if name == "GetFreeMemory" {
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
            "FreeInt" => {
                if self.allocations.remove(&(a[0] as usize)).is_none() {
                    return Ok(0);
                }
                let end = self.allocations.last_key_value().map(|(start, len)| start + len).or(self.heap_start);
                if let Some(end) = end {
                    vm.cells.truncate(end);
                }
                return Ok(1);
            }
            "SetVolume" => system.audio().set_volume((a[0].clamp(0, 10) * 10) as u8),
            "PlaySound" | "PlaySoundEx" | "StopSound" | "StopSoundEx" => self.sound.call(name, a, vm, system, events)?,
            "StartVib" => system.platform().vibrate(a[0].max(0) as u64 * 1000, 100),
            "StopVib" => system.platform().vibrate(0, 0),
            _ => unreachable!(),
        }
        Ok(0)
    }
}
