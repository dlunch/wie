mod aot_cache;
mod audio_sink;
mod database;
mod filesystem;
mod window;

use core::{ops::ControlFlow, str};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    fs::{self, File},
    io::{self, ErrorKind, LineWriter, Write, stderr, stdin, stdout},
    path::{Path, PathBuf},
    sync::{Mutex, mpsc::Sender, mpsc::channel},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use clap::Parser;
use directories::ProjectDirs;
use midir::MidiOutput;
use sentry::{Hub, protocol::Context};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

use wie::{determine_file_type, extract_app_metadata, load_emulator, load_j2me};
use wie_backend::{AudioCommand, Emulator, Event, Filesystem, Font, Instant, KeyCode, NextTick, Options, Platform, ProfileSample, Screen};
use wie_core_arm_native::NativeExecutor;
use wie_j2me::J2MESuite;

use self::{
    aot_cache::AotCache,
    audio_sink::AudioSink,
    database::DatabaseRepository,
    filesystem::CliFilesystem,
    window::{WindowCallbackEvent, WindowHandle, WindowImpl},
};

struct WieCliPlatform {
    audio_tx: Sender<AudioCommand>,
    database_repository: DatabaseRepository,
    filesystem: CliFilesystem,
    font: Font,
    window: WindowHandle,
}

impl WieCliPlatform {
    fn new(window: WindowHandle, font: Font, midi_device: Option<usize>, data_dir: &Path) -> Self {
        let (tx, rx) = channel();
        thread::spawn(move || audio_sink::run(rx, midi_device));

        Self {
            audio_tx: tx,
            database_repository: DatabaseRepository::new(data_dir),
            filesystem: CliFilesystem::new(data_dir),
            font,
            window,
        }
    }
}

#[async_trait::async_trait]
impl Platform for WieCliPlatform {
    fn font(&self) -> &Font {
        &self.font
    }

    fn screen(&self) -> &dyn Screen {
        &self.window
    }

    fn now(&self) -> Instant {
        let now = SystemTime::now();
        let since_the_epoch = now.duration_since(UNIX_EPOCH).unwrap();

        Instant::from_epoch_millis(since_the_epoch.as_millis() as _)
    }

    fn database_repository(&self) -> &dyn wie_backend::DatabaseRepository {
        &self.database_repository
    }

    fn filesystem(&self) -> &dyn Filesystem {
        &self.filesystem
    }

    fn audio_sink(&self) -> Box<dyn wie_backend::AudioSink> {
        Box::new(AudioSink::new(self.audio_tx.clone()))
    }

    fn write_stdout(&self, buf: &[u8]) {
        let str = str::from_utf8(buf).unwrap();

        print!("{str}")
    }

    fn write_stderr(&self, buf: &[u8]) {
        let str = str::from_utf8(buf).unwrap();

        eprint!("{str}")
    }

    fn vibrate(&self, duration_ms: u64, intensity: u8) {
        tracing::info!("vibrate({duration_ms}ms, {intensity}%) - not supported on this platform");
    }

    // The window loop ticks every millisecond.
    fn wake(&self) {}

    async fn text_input(&self, initial: &str) -> Option<String> {
        print!("text input [{initial}]> ");
        stdout().flush().ok()?;
        // shortcut: reading the terminal blocks the window loop, move it off-thread if the CLI must stay responsive.
        let mut line = String::new();
        stdin().read_line(&mut line).ok()?;
        Some(line.trim_end_matches(['\r', '\n']).to_owned())
    }
}

// Emulated APIs slice the number at fixed offsets, so only the lengths of real mobile numbers are accepted.
// An empty number is a handset without one.
fn parse_phone_number(value: &str) -> Result<String, String> {
    if matches!(value.len(), 0 | 10 | 11) {
        Ok(value.to_owned())
    } else {
        Err("phone number must be empty or 10 or 11 characters long".into())
    }
}

#[derive(Parser)]
struct Args {
    #[arg(required_unless_present = "list_midi_devices")]
    filename: Option<String>,
    /// Mount the files of an additional ZIP archive over the app archive. Repeat to overlay archives in the given order.
    #[arg(long, value_name = "PATH", conflicts_with = "delete_storage")]
    additional_archive: Vec<PathBuf>,
    #[arg(long, default_value_t = false)]
    debug: bool,
    /// Phone number reported to the application, empty or 10 or 11 characters long.
    #[arg(long, value_parser = parse_phone_number)]
    phone_number: Option<String>,
    /// Write a flamegraph-folded sampling profile to this path (one line per
    /// flushed batch; `flamegraph.pl` aggregates duplicates).
    #[arg(long)]
    profile_out: Option<PathBuf>,
    /// Select a MIDI output by zero-based index.
    #[arg(long, value_name = "INDEX")]
    midi_device: Option<usize>,
    /// Delete the data the application saved and exit.
    #[arg(long)]
    delete_storage: bool,
    /// List available MIDI output devices and exit.
    #[arg(long, exclusive = true)]
    list_midi_devices: bool,
}

pub fn run() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_writer(stderr)
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let _guard = sentry::init((
        option_env!("SENTRY_DSN"),
        sentry::ClientOptions::new()
            .environment(option_env!("ENVIRONMENT").unwrap_or("development"))
            .release(option_env!("SENTRY_RELEASE").unwrap_or("local")),
    ));

    let args = Args::parse();

    if args.list_midi_devices {
        return list_midi_devices();
    }

    let directories = ProjectDirs::from("net", "dlunch", "wie").ok_or_else(|| anyhow::anyhow!("Unable to determine application directories"))?;
    let filename = args.filename.as_deref().ok_or_else(|| anyhow::anyhow!("filename is required"))?;
    if !args.additional_archive.is_empty() && !filename.to_ascii_lowercase().ends_with(".zip") {
        anyhow::bail!("Additional data requires a ZIP app archive");
    }

    if args.delete_storage {
        let filename = filename.replace(".jad", ".jar");
        let bytes = fs::read(&filename)?;
        let pid = extract_app_metadata(&filename, &bytes, determine_file_type(&filename, &bytes)?)?.id;
        delete_storage(&pid, directories.data_dir())?;
        println!("Deleted storage of {pid}");
        return Ok(());
    }

    let additional_archives = args.additional_archive.iter().map(fs::read).collect::<io::Result<_>>()?;
    let profile = args.profile_out.as_ref().map(|path| profile_callback(path)).transpose()?;
    let cache = Box::new(AotCache {
        directory: directories.cache_dir().join("native-aot"),
    });
    let options = Options {
        phone_number: args.phone_number,
        enable_gdbserver: args.debug,
        aot: Some(Box::new(NativeExecutor::new(Some(cache)))),
        profile,
        ..Default::default()
    };

    start(filename, additional_archives, options, args.midi_device, directories.data_dir())
}

fn delete_storage(pid: &str, data_dir: &Path) -> anyhow::Result<()> {
    let directories = [CliFilesystem::new(data_dir).root(pid), Some(DatabaseRepository::new(data_dir).root(pid))];
    for directory in directories.into_iter().flatten() {
        match fs::remove_dir_all(directory) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}

fn list_midi_devices() -> anyhow::Result<()> {
    let midi_out = MidiOutput::new("wie")?;
    for (index, port) in midi_out.ports().iter().enumerate() {
        let name = midi_out.port_name(port).unwrap_or_else(|_| "<unknown>".to_string());
        println!("{index}: {name}");
    }
    Ok(())
}

fn profile_callback(path: &PathBuf) -> anyhow::Result<wie_backend::ProfileCallback> {
    let writer = Mutex::new(LineWriter::new(File::create(path)?));
    Ok(Box::new(move |batch: Vec<ProfileSample>| {
        let mut writer = writer.lock().unwrap();
        for sample in batch {
            let folded: Vec<String> = sample.stack.iter().rev().map(|pc| format!("0x{pc:x}")).collect();
            let _ = writeln!(writer, "{} {}", folded.join(";"), sample.count);
        }
    }))
}

fn start(filename: &str, additional_archives: Vec<Vec<u8>>, options: Options, midi_device: Option<usize>, data_dir: &Path) -> anyhow::Result<()> {
    let _scope = Hub::current().push_scope();
    let window = WindowImpl::new(240, 320)?;
    let font = Font::try_from_static(include_bytes!("../assets/neodgm.ttf"))?;
    let platform = Box::new(WieCliPlatform::new(window.handle(), font, midi_device, data_dir));

    let buf = fs::read(filename)?;
    tracing::info!("Preparing emulator...");
    let mut emulator: Box<dyn Emulator> = if filename.ends_with("jad") {
        let jar_filename = filename.replace(".jad", ".jar");
        let jar = fs::read(&jar_filename)?;
        set_app_context(&jar_filename, &jar);

        let jar_filename = jar_filename.rsplit(['/', '\\']).next().unwrap().to_owned();

        load_j2me(platform, J2MESuite::from_jad_jar(&buf, jar_filename, jar), options)?
    } else {
        set_app_context(filename, &buf);
        load_emulator(filename, buf, additional_archives, platform, options)?
    };

    let mut key_events = HashMap::new();
    let mut ready = false;
    window.run(move |event| {
        match event {
            WindowCallbackEvent::Update => {
                let now = SystemTime::now();

                for entry in key_events.iter_mut() {
                    let (keycode, time) = entry;

                    // TODO const
                    if now.duration_since(*time).unwrap().as_millis() > 100 {
                        emulator.handle_event(Event::Keyrepeat(*keycode));
                        *time = now;
                    }
                }

                if matches!(emulator.tick()?, NextTick::Exited) {
                    return Ok(ControlFlow::Break(()));
                }
                if !ready && !emulator.is_preparing() {
                    ready = true;
                    tracing::info!("Emulator ready.");
                }
            }
            WindowCallbackEvent::Redraw => emulator.handle_event(Event::Redraw),
            WindowCallbackEvent::Keydown(x) => {
                if ready && let Some(keycode) = convert_key(x) {
                    let entry = key_events.entry(keycode);
                    if let Entry::Vacant(entry) = entry {
                        emulator.handle_event(Event::Keydown(keycode));

                        let now = SystemTime::now();

                        entry.insert(now);
                    }
                }
            }
            WindowCallbackEvent::Keyup(x) => {
                if let Some(keycode) = convert_key(x)
                    && key_events.contains_key(&keycode)
                {
                    key_events.remove(&keycode);
                    emulator.handle_event(Event::Keyup(keycode));
                }
            }
        }

        Ok(ControlFlow::Continue(()))
    })
}

fn set_app_context(filename: &str, bytes: &[u8]) {
    let mut context = [("filename".into(), filename.rsplit(['/', '\\']).next().unwrap().into())]
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    // Diagnostics must not make optional app metadata a prerequisite for execution.
    if let Ok(file_type) = determine_file_type(filename, bytes) {
        let platform = file_type.name();
        if let Ok(metadata) = extract_app_metadata(filename, bytes, file_type) {
            // Stack-only grouping merges unrelated apps that fail in the same host frames.
            sentry::configure_scope(|scope| scope.set_fingerprint(Some(&["{{ default }}", platform, &metadata.id])));
            context.insert("id".into(), metadata.id.into());
            context.insert("title".into(), metadata.title.into());
        }
    }
    sentry::configure_scope(|scope| scope.set_context("emulated_app", Context::Other(context)));
}

fn select_midi_output_index(port_count: usize, requested: Option<usize>) -> Option<usize> {
    requested.filter(|&index| index < port_count).or_else(|| port_count.checked_sub(1))
}

fn convert_key(key: PhysicalKey) -> Option<KeyCode> {
    match key {
        PhysicalKey::Code(WinitKeyCode::Digit1) => Some(KeyCode::NUM1),
        PhysicalKey::Code(WinitKeyCode::Digit2) => Some(KeyCode::NUM2),
        PhysicalKey::Code(WinitKeyCode::Digit3) => Some(KeyCode::NUM3),
        PhysicalKey::Code(WinitKeyCode::KeyQ) => Some(KeyCode::NUM4),
        PhysicalKey::Code(WinitKeyCode::KeyW) => Some(KeyCode::NUM5),
        PhysicalKey::Code(WinitKeyCode::KeyE) => Some(KeyCode::NUM6),
        PhysicalKey::Code(WinitKeyCode::KeyA) => Some(KeyCode::NUM7),
        PhysicalKey::Code(WinitKeyCode::KeyS) => Some(KeyCode::NUM8),
        PhysicalKey::Code(WinitKeyCode::KeyD) => Some(KeyCode::NUM9),
        PhysicalKey::Code(WinitKeyCode::KeyZ) => Some(KeyCode::STAR),
        PhysicalKey::Code(WinitKeyCode::KeyX) => Some(KeyCode::NUM0),
        PhysicalKey::Code(WinitKeyCode::KeyC) => Some(KeyCode::HASH),
        PhysicalKey::Code(WinitKeyCode::Numpad0) => Some(KeyCode::NUM0),
        PhysicalKey::Code(WinitKeyCode::Numpad1) => Some(KeyCode::NUM1),
        PhysicalKey::Code(WinitKeyCode::Numpad2) => Some(KeyCode::NUM2),
        PhysicalKey::Code(WinitKeyCode::Numpad3) => Some(KeyCode::NUM3),
        PhysicalKey::Code(WinitKeyCode::Numpad4) => Some(KeyCode::NUM4),
        PhysicalKey::Code(WinitKeyCode::Numpad5) => Some(KeyCode::NUM5),
        PhysicalKey::Code(WinitKeyCode::Numpad6) => Some(KeyCode::NUM6),
        PhysicalKey::Code(WinitKeyCode::Numpad7) => Some(KeyCode::NUM7),
        PhysicalKey::Code(WinitKeyCode::Numpad8) => Some(KeyCode::NUM8),
        PhysicalKey::Code(WinitKeyCode::Numpad9) => Some(KeyCode::NUM9),
        PhysicalKey::Code(WinitKeyCode::Space) => Some(KeyCode::OK),
        PhysicalKey::Code(WinitKeyCode::Enter) => Some(KeyCode::OK),
        PhysicalKey::Code(WinitKeyCode::NumpadEnter) => Some(KeyCode::OK),
        PhysicalKey::Code(WinitKeyCode::ArrowUp) => Some(KeyCode::UP),
        PhysicalKey::Code(WinitKeyCode::ArrowDown) => Some(KeyCode::DOWN),
        PhysicalKey::Code(WinitKeyCode::ArrowLeft) => Some(KeyCode::LEFT),
        PhysicalKey::Code(WinitKeyCode::ArrowRight) => Some(KeyCode::RIGHT),
        PhysicalKey::Code(WinitKeyCode::Backspace) => Some(KeyCode::CLEAR),
        PhysicalKey::Code(WinitKeyCode::ShiftLeft) => Some(KeyCode::LEFT_SOFT_KEY),
        PhysicalKey::Code(WinitKeyCode::ShiftRight) => Some(KeyCode::RIGHT_SOFT_KEY),
        PhysicalKey::Code(WinitKeyCode::Backquote) => Some(KeyCode::VOLUME_UP),
        PhysicalKey::Code(WinitKeyCode::Tab) => Some(KeyCode::VOLUME_DOWN),
        PhysicalKey::Code(WinitKeyCode::F1) => Some(KeyCode::CALL),
        PhysicalKey::Code(WinitKeyCode::F2) => Some(KeyCode::HANGUP),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use clap::Parser;

    use wie_backend::{DatabaseRepository as _, Filesystem};

    use super::{Args, CliFilesystem, DatabaseRepository, delete_storage, select_midi_output_index};

    #[futures_test::test]
    async fn deletes_only_the_storage_of_the_given_app() -> Result<()> {
        let root = tempfile::tempdir()?;
        let repository = DatabaseRepository::new(root.path());
        let filesystem = CliFilesystem::new(root.path());
        for pid in ["app", "other"] {
            repository.create("save", pid).await?;
            assert!(filesystem.create_directory(pid, "empty").await?);
            assert_eq!(filesystem.write(pid, "save", 0, b"data").await?, 4);
        }

        delete_storage("app", root.path())?;
        delete_storage("app", root.path())?;

        assert!(!repository.exists("save", "app").await?);
        assert!(!filesystem.exists("app", "save").await?);
        assert!(!filesystem.is_directory("app", "empty").await?);
        assert!(repository.exists("save", "other").await?);
        assert!(filesystem.exists("other", "save").await?);
        assert!(filesystem.is_directory("other", "empty").await?);

        assert!(filesystem.list("app", "").await?.is_empty());
        let mut names = filesystem.list("other", "").await?;
        names.sort();
        assert_eq!(names, ["empty", "save"]);
        assert_eq!(filesystem.write("other", "empty/slot", 0, b"data").await?, 4);
        assert_eq!(filesystem.list("other", "empty").await?, ["slot"]);
        assert!(!filesystem.remove_directory("other", "empty").await?);
        assert!(filesystem.remove("other", "empty/slot").await?);
        assert!(filesystem.remove_directory("other", "empty").await?);
        assert!(!filesystem.is_directory("other", "empty").await?);
        Ok(())
    }

    #[test]
    fn selects_midi_port_by_index() {
        for index in 0..3 {
            assert_eq!(select_midi_output_index(3, Some(index)), Some(index));
        }
        assert_eq!(select_midi_output_index(3, None), Some(2));
        assert_eq!(select_midi_output_index(2, Some(2)), Some(1));
        assert_eq!(select_midi_output_index(0, Some(0)), None);
    }

    #[test]
    fn rejects_phone_number_of_wrong_length() {
        assert!(Args::try_parse_from(["wie", "app.jar", "--phone-number", "010"]).is_err());
        for number in ["0111234567", ""] {
            assert_eq!(
                Args::try_parse_from(["wie", "app.jar", "--phone-number", number])
                    .unwrap()
                    .phone_number
                    .as_deref(),
                Some(number)
            );
        }
    }
}
