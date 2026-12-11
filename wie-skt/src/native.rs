mod api;
mod context;
mod image;
mod shared_buffer;

use alloc::{boxed::Box, collections::BTreeMap, string::String, vec::Vec};

use wie_backend::{DEFAULT_PHONE_NUMBER, DefaultTaskRunner, Emulator, Event, NextTick, Options, Platform, System};
use wie_core_arm::{Allocator, ArmCore};
use wie_midp::classes::net::wie::MIDPKeyCode;
use wie_util::Result;
use wie_wipi_java::classes::net::wie::WIPIKeyCode;

use crate::SktNativeArchive;

pub struct SktNativeEmulator {
    core: ArmCore,
    system: System,
}

impl SktNativeEmulator {
    pub fn from_archive(
        platform: Box<dyn Platform>,
        files: BTreeMap<String, Vec<u8>>,
        additional_archives: Vec<BTreeMap<String, Vec<u8>>>,
        mut options: Options,
    ) -> Result<Self> {
        let archive = SktNativeArchive::parse(&files)?;
        if let Some((width, height)) = options.screen_size {
            platform.screen().resize(width, height)?;
        }
        let system = System::new(platform, archive.pid, archive.pid, DefaultTaskRunner);
        let phone_number = options.phone_number.take().unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into());
        let mut core = ArmCore::new(options)?;
        Allocator::init(&mut core)?;
        let root = api::install(&mut core, system.clone(), phone_number)?;
        let clet = image::load(&mut core, &system, archive.image, root)?;
        tracing::info!("Loading SKT WIPI-C application {}, startClet={:#x}", archive.pid, clet.start);
        for (name, data) in files.into_iter().chain(additional_archives.into_iter().flatten()) {
            system.filesystem().add_virtual(&name, data);
        }

        let host = system.clone();
        let mut cpu = core.clone();
        let task = core.run_in_thread(move || async move {
            cpu.prepare_execution().await?;
            cpu.run_function::<()>(clet.start, &[0, 0]).await?;
            loop {
                let listener = host.event_queue().listen();
                let event = host.event_queue().pop();
                match event {
                    Some(Event::Redraw | Event::Repaint) => {
                        let screen = host.platform().screen();
                        let dimensions = [0, 0, screen.width(), screen.height()];
                        cpu.run_function::<()>(clet.paint, &dimensions).await?;
                    }
                    Some(event @ (Event::Keydown(key) | Event::Keyup(key) | Event::Keyrepeat(key))) => {
                        // MChal.h assigns 1 to EXIT, followed by key press, release and repeat.
                        let kind = match event {
                            Event::Keydown(_) => 2,
                            Event::Keyup(_) => 3,
                            _ => 4,
                        };
                        let key = WIPIKeyCode::from_midp_raw(MIDPKeyCode::from_key_code(key) as i32);
                        cpu.run_function::<()>(clet.event, &[kind, key as u32, 0]).await?;
                    }
                    Some(Event::Notify { r#type, param1, param2 }) => {
                        cpu.run_function::<()>(clet.event, &[r#type as u32, param1 as u32, param2 as u32]).await?;
                    }
                    Some(Event::Timer { callback, .. }) => callback().await?,
                    Some(Event::TextInput { .. }) => {}
                    None => listener.await,
                }
            }
        })?;
        system.spawn(move || task);
        Ok(Self { core, system })
    }
}

impl Emulator for SktNativeEmulator {
    fn is_preparing(&self) -> bool {
        self.core.is_preparing()
    }

    fn handle_event(&mut self, event: Event) {
        self.system.event_queue().push(event);
    }

    fn tick(&mut self) -> Result<NextTick> {
        self.system.tick()
    }
}
