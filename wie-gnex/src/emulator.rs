use alloc::{
    boxed::Box,
    collections::VecDeque,
    format,
    string::{String, ToString},
    sync::Arc,
    vec::Vec,
};

use event_listener::Event as Wake;
use futures::future::select;
use spin::Mutex;

use wie_backend::{DEFAULT_PHONE_NUMBER, DefaultTaskRunner, Emulator, Event, Instant, KeyCode, NextTick, Options, Platform, ScopedTask, System};
use wie_util::{Result, WieError};

use crate::{
    library::Library,
    sgs::Sgs,
    vm::{Step, Vm},
};

#[derive(Copy, Clone, PartialEq)]
enum GuestEvent {
    Start,
    End,
    Key(i32),
    Timeout(usize),
    Result(i32, i32),
    Redraw,
}

struct Timer {
    deadline: Instant,
    repeat_ms: Option<u64>,
}

#[derive(Default)]
struct Queue {
    pending: VecDeque<GuestEvent>,
    timers: [Option<Timer>; 3],
}

impl Queue {
    fn expire(&mut self, now: Instant) {
        let mut ids = [0usize, 1, 2];
        ids.sort_by_key(|&id| self.timers[id].as_ref().map(|timer| timer.deadline));
        for id in ids {
            let Some(timer) = &mut self.timers[id] else { continue };
            let deadline = timer.deadline;
            if deadline > now {
                break;
            }
            let event = GuestEvent::Timeout(id);
            if !self.pending.contains(&event) {
                self.pending.push_back(event);
            }
            if let Some(period) = timer.repeat_ms {
                // Preserve the original phase even when several periods elapsed during one handler.
                timer.deadline = now + (period - (now - deadline) % period);
            } else {
                self.timers[id] = None;
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct Events {
    queue: Arc<Mutex<Queue>>,
    wake: Arc<Wake>,
}

impl Events {
    pub fn timer(&self, id: usize, period: i32, repeat: bool, now: Instant) {
        let mut queue = self.queue.lock();
        queue.pending.retain(|event| *event != GuestEvent::Timeout(id));
        queue.timers[id] = (period > 0).then(|| Timer {
            deadline: now + period as u64,
            repeat_ms: repeat.then_some(period as u64),
        });
        self.wake.notify(1);
    }

    pub fn exit(&self) {
        self.queue.lock().pending.push_front(GuestEvent::End);
        self.wake.notify(1);
    }

    pub fn result(&self, code: i32, data2: i32) {
        self.queue.lock().pending.push_back(GuestEvent::Result(code, data2));
        self.wake.notify(1);
    }

    async fn next(&self, system: &System) -> GuestEvent {
        loop {
            let wake = self.wake.listen();
            let now = system.platform().now();
            let deadline = {
                let mut queue = self.queue.lock();
                queue.expire(now);
                if let Some(event) = queue.pending.pop_front() {
                    return event;
                }
                queue.timers.iter().flatten().map(|timer| timer.deadline).min()
            };
            if let Some(deadline) = deadline {
                select(wake, system.sleep(deadline - now)).await;
            } else {
                wake.await;
            }
        }
    }
}

pub struct GnexEmulator {
    _runtime: ScopedTask,
    system: System,
    events: Events,
    gnex: bool,
}

impl GnexEmulator {
    pub fn new(
        platform: Box<dyn Platform>,
        pid: &str,
        bytes: &[u8],
        files: impl Iterator<Item = (String, Vec<u8>)>,
        options: Options,
    ) -> Result<Self> {
        let mut sgs = Sgs::parse(bytes)?;
        // Each LCDCLASS bit denotes a range. Use one handset drawable per class,
        // preferring the SDK default (class 2) for multi-class packages.
        const DRAWABLES: [(u32, u32); 7] = [(96, 64), (120, 80), (128, 128), (176, 178), (176, 220), (240, 297), (320, 240)];
        let (class, (width, height)) = if let Some((w, h)) = options.screen_size {
            let class = match (w, h) {
                (_, ..80) => 0,
                (_, ..128) => 1,
                (_, ..176) => 2,
                (_, ..210) => 3,
                (..256, ..256) => 4,
                (..256, ..320) => 5,
                _ => 6,
            };
            (class, (w, h))
        } else {
            let class = [2, 0, 1, 3, 4, 5, 6]
                .into_iter()
                .find(|class| sgs.lcd_class & (1 << class) != 0)
                .ok_or_else(|| WieError::FatalError("Empty SGS LCD class mask".into()))?;
            (class, DRAWABLES[class as usize])
        };
        platform.screen().resize(width, height)?;
        let system = System::new(platform, pid, pid, DefaultTaskRunner);
        for (name, bytes) in sgs.files.drain(..).chain(files) {
            let path = name.to_ascii_lowercase();
            system
                .filesystem()
                .add_virtual(if path == "user.dat" { "usernv.sys" } else { &path }, bytes);
        }
        let gnex = sgs.gnex;
        let start_data = if gnex {
            sgs.direct_run as i32
        } else if sgs.app_type == 4 {
            1
        } else {
            sgs.app_type as i32
        };
        let agent = sgs.agent_type as i32;
        let mut vm = Vm::new(sgs)?;
        let size_index = if gnex { 4 } else { 1 };
        vm.cells[vm.symbols[size_index]] = width as i32;
        vm.cells[vm.symbols[size_index + 1]] = height as i32;
        vm.cells[vm.symbols[0]] = start_data;
        if gnex {
            vm.cells[vm.symbols[1]] = agent;
        }
        let events = Events::default();
        events.queue.lock().pending.push_back(GuestEvent::Start);
        let runtime_events = events.clone();
        let runtime_system = system.clone();
        let library = Library::new(
            width,
            height,
            options.phone_number.unwrap_or_else(|| DEFAULT_PHONE_NUMBER.to_string()),
            class,
        );
        let runtime = system.spawn_scoped(move || run(vm, library, runtime_system, runtime_events));
        Ok(Self {
            _runtime: runtime,
            system,
            events,
            gnex,
        })
    }
}

async fn run(mut vm: Vm, mut library: Library, system: System, events: Events) -> Result<()> {
    let mut steps = 0;
    loop {
        let event = events.next(&system).await;
        let entry = match event {
            GuestEvent::Start => 0,
            GuestEvent::End => 1,
            GuestEvent::Timeout(id) => {
                vm.cells[vm.symbols[0]] = id as i32;
                if id == 0 {
                    let frame = if vm.gnex { 6 } else { 3 };
                    for (index, modulus) in [5040, 2, 3, 6].into_iter().enumerate() {
                        let cell = &mut vm.cells[vm.symbols[frame + index]];
                        *cell = (*cell + 1) % modulus;
                    }
                }
                2
            }
            GuestEvent::Key(key) => {
                vm.cells[vm.symbols[0]] = key;
                3
            }
            GuestEvent::Result(code, data2) => {
                vm.cells[vm.symbols[0]] = code;
                if vm.gnex {
                    vm.cells[vm.symbols[1]] = data2;
                }
                6
            }
            GuestEvent::Redraw => {
                library.graphics.redraw(&system);
                continue;
            }
        };
        if vm.start(entry)? {
            loop {
                if steps == 2048 {
                    system.yield_now().await;
                    steps = 0;
                }
                steps += 1;
                match vm.step()? {
                    Step::Continue => {}
                    Step::Library(number, pc) => {
                        if library
                            .call(number, &mut vm, &system, &events)
                            .await
                            .map_err(|error| WieError::FatalError(format!("SGS at {pc:#x}: {error}")))?
                        {
                            break;
                        }
                    }
                    Step::End => break,
                }
            }
        }
        if event == GuestEvent::End {
            system.platform().exit();
            return Ok(());
        }
    }
}

impl Emulator for GnexEmulator {
    fn handle_event(&mut self, event: Event) {
        let mut queue = self.events.queue.lock();
        queue.expire(self.system.platform().now());
        let event = match event {
            Event::Redraw | Event::Repaint => GuestEvent::Redraw,
            Event::Keydown(KeyCode::HANGUP) => GuestEvent::End,
            Event::Keydown(key) | Event::Keyup(key) | Event::Keyrepeat(key) => {
                let code = match key {
                    KeyCode::NUM1 => 1,
                    KeyCode::NUM2 => 2,
                    KeyCode::NUM3 => 3,
                    KeyCode::NUM4 => 4,
                    KeyCode::NUM5 => 5,
                    KeyCode::NUM6 => 6,
                    KeyCode::NUM7 => 7,
                    KeyCode::NUM8 => 8,
                    KeyCode::NUM9 => 9,
                    KeyCode::NUM0 => 10,
                    KeyCode::STAR => 11,
                    KeyCode::HASH => 12,
                    KeyCode::CLEAR => 13,
                    KeyCode::CALL => 14,
                    KeyCode::HANGUP => 15,
                    KeyCode::LEFT => 16,
                    KeyCode::RIGHT => 17,
                    KeyCode::UP => 18,
                    KeyCode::DOWN => 19,
                    KeyCode::OK => 20,
                    KeyCode::LEFT_SOFT_KEY => 21,
                    KeyCode::RIGHT_SOFT_KEY => 22,
                    KeyCode::VOLUME_UP => 59,
                    KeyCode::VOLUME_DOWN => 60,
                };
                if matches!(event, Event::Keyup(_)) {
                    if !self.gnex {
                        return;
                    }
                    GuestEvent::Key(0xff)
                } else {
                    GuestEvent::Key(code | if matches!(event, Event::Keyrepeat(_)) { 0x80 } else { 0 })
                }
            }
            _ => return,
        };
        queue.pending.push_back(event);
        self.events.wake.notify(1);
    }

    fn tick(&mut self) -> Result<NextTick> {
        self.events.queue.lock().expire(self.system.platform().now());
        self.system.tick()
    }

    fn is_preparing(&self) -> bool {
        false
    }
}
