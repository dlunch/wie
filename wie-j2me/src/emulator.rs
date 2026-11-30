use alloc::{
    borrow::ToOwned,
    boxed::Box,
    collections::btree_map::BTreeMap,
    format, str,
    string::{String, ToString},
    vec::Vec,
};

use jvm::{Result as JvmResult, runtime::JavaLangString};

use wie_backend::{DEFAULT_PHONE_NUMBER, DefaultTaskRunner, Emulator, Event, Instant, KeyCode, Options, Platform, System, extract_zip};
use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation};
use wie_midp::classes::javax::microedition::lcdui::{Canvas, CanvasKeyProfile};
use wie_midp_vendor::classes::com::siemens::ExtendedImage;
use wie_util::{Result, WieError};

// Both monochrome releases advance once per blit, with no game timer.
// Pro Color uses the same crane step and explicitly paces it at 111 ms.
const STACK_ATTACK_II_FRAME_INTERVAL_MS: i32 = 111;

pub struct J2MEEmulator {
    system: System,
    paced_keys: Option<PacedKeys>,
    monochrome: bool,
}

struct PacedKey {
    code: KeyCode,
    released: bool,
    release_after: Option<Instant>,
}

struct PacedKeys {
    interval_ms: u64,
    keys: Vec<PacedKey>,
}

impl PacedKeys {
    fn new(interval_ms: u64) -> Self {
        Self {
            interval_ms,
            keys: Vec::new(),
        }
    }

    fn enqueue(&mut self, event: Event, mut push: impl FnMut(Event)) {
        match event {
            Event::Keydown(code) => {
                // A later press supersedes the old latch in these games.
                // Send pending releases first so they cannot clear that press.
                self.keys.retain(|key| {
                    if key.released {
                        push(Event::Keyup(key.code));
                        false
                    } else {
                        key.code != code
                    }
                });
                self.keys.push(PacedKey {
                    code,
                    released: false,
                    release_after: None,
                });
            }
            Event::Keyup(code) => {
                if let Some(key) = self.keys.iter_mut().find(|key| key.code == code) {
                    key.released = true;
                    return;
                }
            }
            _ => {}
        }
        push(event);
    }

    fn after_tick(&mut self, tick_start: Instant, mut push: impl FnMut(Event)) {
        self.keys.retain_mut(|key| {
            // Start from the first tick that processed the press, then run
            // a tick at or beyond one game step before queuing its release.
            let release_after = *key.release_after.get_or_insert(tick_start + self.interval_ms);
            if key.released && tick_start >= release_after {
                push(Event::Keyup(key.code));
                false
            } else {
                true
            }
        });
    }
}

impl J2MEEmulator {
    pub fn jar_metadata(jar: &[u8]) -> Result<Option<(String, Option<Vec<u8>>)>> {
        let files = extract_zip(jar)?;
        let Some((_, manifest)) = files.iter().find(|(path, _)| path.eq_ignore_ascii_case("META-INF/MANIFEST.MF")) else {
            return Ok(None);
        };
        Ok(Self::metadata(J2MEDescriptor::parse(manifest), &files))
    }

    pub fn loadable_archive(files: &BTreeMap<String, Vec<u8>>) -> bool {
        Self::archive_suite(files).is_some()
    }

    pub fn archive_metadata(files: &BTreeMap<String, Vec<u8>>) -> Result<Option<(String, Option<Vec<u8>>)>> {
        let Some((_, jar, descriptor)) = Self::archive_suite(files) else {
            return Ok(None);
        };
        Ok(Self::metadata(descriptor, &extract_zip(jar)?))
    }

    pub fn from_archive(platform: Box<dyn Platform>, files: BTreeMap<String, Vec<u8>>, options: Options) -> Result<Self> {
        let (filename, jar, descriptor) = Self::archive_suite(&files).ok_or_else(|| WieError::FatalError("Expected one JAD and its JAR".into()))?;
        let jar = [(filename.to_owned(), jar.to_vec())].into_iter().collect();
        Self::load(platform, filename, descriptor, &jar, options)
    }

    fn archive_suite(files: &BTreeMap<String, Vec<u8>>) -> Option<(&str, &[u8], J2MEDescriptor)> {
        let mut jars = files.iter().filter(|(name, _)| name.to_ascii_lowercase().ends_with(".jar"));
        let mut jads = files.iter().filter(|(name, _)| name.to_ascii_lowercase().ends_with(".jad"));
        let (filename, jar) = jars.next()?;
        let (_, jad) = jads.next()?;
        if jars.next().is_some() || jads.next().is_some() {
            return None;
        }

        let descriptor = J2MEDescriptor::parse(jad);
        if let Some(size) = descriptor.properties.get("MIDlet-Jar-Size")
            && size.parse::<usize>().ok() != Some(jar.len())
        {
            return None;
        }
        Some((filename, jar, descriptor))
    }

    fn metadata(descriptor: J2MEDescriptor, files: &BTreeMap<String, Vec<u8>>) -> Option<(String, Option<Vec<u8>>)> {
        if descriptor.name.is_empty() || descriptor.main_class_name.is_empty() {
            return None;
        }

        let icon = if descriptor.icon.is_empty() {
            None
        } else {
            files.get(descriptor.icon.trim_start_matches('/')).cloned()
        };

        Some((descriptor.name, icon))
    }

    pub fn from_jad_jar(platform: Box<dyn Platform>, jad: Vec<u8>, jar_filename: String, jar: Vec<u8>, options: Options) -> Result<Self> {
        let descriptor = J2MEDescriptor::parse(&jad);

        let files = [(jar_filename.to_owned(), jar)].into_iter().collect();
        Self::load(platform, &jar_filename, descriptor, &files, options)
    }

    pub fn from_jar(platform: Box<dyn Platform>, jar_filename: &str, jar: Vec<u8>, options: Options) -> Result<Self> {
        let contents = extract_zip(&jar)?;
        let (_, manifest) = contents
            .iter()
            .find(|(path, _)| path.eq_ignore_ascii_case("META-INF/MANIFEST.MF"))
            .ok_or_else(|| WieError::FatalError("JAR manifest not found".into()))?;
        let descriptor = J2MEDescriptor::parse(manifest);
        let files = [(jar_filename.to_owned(), jar)].into_iter().collect();

        Self::load(platform, jar_filename, descriptor, &files, options)
    }

    fn load(
        platform: Box<dyn Platform>,
        jar_filename: &str,
        descriptor: J2MEDescriptor,
        files: &BTreeMap<String, Vec<u8>>,
        options: Options,
    ) -> Result<Self> {
        if descriptor.name.is_empty() || descriptor.main_class_name.is_empty() {
            return Err(WieError::FatalError("MIDlet-1 name or main class not found".into()));
        }
        let property = |name| descriptor.properties.get(name).map(String::as_str);
        let main_class = descriptor.main_class_name.as_str();
        let vendor = property("MIDlet-Vendor");
        let version = property("MIDlet-Version");
        let monochrome = main_class == "StackAttack2.StackAttack2"
            && (matches!((vendor, version), (Some("Siemens AG"), Some("1.01" | "1.61 / SLG 01")))
                // Standalone repacks can omit the properties supplied by the JAD.
                || (vendor.is_none() && version.is_none() && descriptor.name == "StackAttack2"));
        let (size, key_profile, minimum_frame_interval) = match (main_class, vendor, version, property("MIDlet-Description")) {
            _ if monochrome => (Some((101, 64)), Some(CanvasKeyProfile::Siemens), STACK_ATTACK_II_FRAME_INTERVAL_MS),
            ("StackAttack2", Some("Mobile Scope AG"), Some("1.08"), _) => (Some((101, 80)), None, 0),
            ("StackAttackIso", Some("www.handy-games.com GmbH"), Some("1.0"), _) => (Some((132, 176)), Some(CanvasKeyProfile::Siemens), 0),
            ("StackAttack4", _, _, Some("LG3")) => (Some((132, 176)), Some(CanvasKeyProfile::Siemens), 0),
            ("StackAttack4", _, _, Some("LG91")) => (None, Some(CanvasKeyProfile::Lg), 0),
            _ => (None, None, 0),
        };
        if let Some((width, height)) = size {
            platform.screen().resize(width, height)?;
        }
        let storage_namespace = options.storage_namespace.as_deref().unwrap_or(&descriptor.name);
        let system = System::new(platform, storage_namespace, &descriptor.name, DefaultTaskRunner);

        for (path, data) in files {
            system.filesystem().add_virtual(path, data.clone());
        }

        let system_clone = system.clone();
        let jar_filename = jar_filename.to_owned();
        let phone_number = options.phone_number.unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into());

        system.spawn(async move || {
            Self::do_start(
                &system_clone,
                jar_filename,
                descriptor.properties,
                descriptor.main_class_name,
                &phone_number,
                key_profile,
                minimum_frame_interval,
            )
            .await
        });

        let paced_keys = (minimum_frame_interval > 0).then(|| PacedKeys::new(minimum_frame_interval as u64));
        Ok(J2MEEmulator {
            system,
            paced_keys,
            monochrome,
        })
    }

    #[tracing::instrument(name = "start", skip_all)]
    async fn do_start(
        system: &System,
        jar_filename: String,
        properties: BTreeMap<String, String>,
        main_class_name: String,
        phone_number: &str,
        key_profile: Option<CanvasKeyProfile>,
        minimum_frame_interval: i32,
    ) -> Result<()> {
        let properties = properties
            .into_iter()
            .map(|(k, v)| (format!("wie.appProperty.{k}"), v))
            .collect::<Vec<_>>();
        let properties = [
            ("microedition.platform", "wie"),
            ("microedition.locale", "en"),
            ("wie.phoneNumber", phone_number),
        ]
        .into_iter()
        .chain(properties.iter().map(|(k, v)| (k.as_ref(), v.as_ref())))
        .collect::<Vec<_>>();

        let protos = [
            wie_midp::get_protos().into(),
            wie_midp::classes::javax::microedition::m3g::get_protos().into(),
            wie_midp_vendor::get_protos().into(),
        ];
        let jvm = JvmSupport::new_jvm(system, Some(&jar_filename), Box::new(protos), &properties, RustJavaJvmImplementation).await?;

        if let Some(key_profile) = key_profile
            && let Err(error) = Canvas::set_key_profile(&jvm, key_profile).await
        {
            return Err(JvmSupport::to_wie_err(&jvm, error).await);
        }
        if minimum_frame_interval > 0
            && let Err(error) = ExtendedImage::set_minimum_frame_interval(&jvm, minimum_frame_interval).await
        {
            return Err(JvmSupport::to_wie_err(&jvm, error).await);
        }
        let main_class_name = main_class_name.replace('.', "/");

        // Resolve with the system loader before entering the rustjar-loaded Launcher.
        if let Err(error) = jvm.resolve_class(&main_class_name).await {
            return Err(JvmSupport::to_wie_err(&jvm, error).await);
        }
        let main_class_java = JavaLangString::from_rust_string(&jvm, &main_class_name).await.unwrap();

        let result: JvmResult<()> = jvm
            .invoke_static("net/wie/Launcher", "start", "(Ljava/lang/String;)V", (main_class_java,))
            .await;

        if let Err(x) = result {
            return Err(JvmSupport::to_wie_err(&jvm, x).await);
        }

        Ok(())
    }
}

impl Emulator for J2MEEmulator {
    fn is_preparing(&self) -> bool {
        false
    }

    fn is_monochrome(&self) -> bool {
        self.monochrome
    }

    fn handle_event(&mut self, event: Event) {
        if let Some(keys) = &mut self.paced_keys {
            keys.enqueue(event, |event| self.system.event_queue().push(event));
        } else {
            self.system.event_queue().push(event);
        }
    }

    fn tick(&mut self) -> Result<()> {
        let Some(keys) = &mut self.paced_keys else {
            return self.system.tick();
        };
        let tick_start = self.system.platform().now();
        self.system.tick()?;
        keys.after_tick(tick_start, |event| self.system.event_queue().push(event));
        Ok(())
    }
}

struct J2MEDescriptor {
    name: String,
    main_class_name: String,
    icon: String,
    properties: BTreeMap<String, String>,
}

impl J2MEDescriptor {
    pub fn parse(data: &[u8]) -> Self {
        let lines = data.split(|x| *x == b'\n');

        let mut properties = BTreeMap::new();
        let mut logical_lines: Vec<String> = Vec::new();

        for line in lines {
            let Ok(line) = str::from_utf8(line) else {
                continue;
            };
            let line = line.trim_end_matches('\r');

            if let Some(continuation) = line.strip_prefix(' ') {
                if let Some(previous) = logical_lines.last_mut() {
                    previous.push_str(continuation);
                }
            } else {
                logical_lines.push(line.to_string());
            }
        }

        for line in logical_lines {
            let line = line.trim();

            if line.is_empty() {
                continue;
            }

            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            properties.insert(key.to_string(), value.to_string());
        }

        Self::from_properties(properties)
    }

    fn from_properties(properties: BTreeMap<String, String>) -> Self {
        let mut name = String::new();
        let mut main_class_name = String::new();
        let mut icon = String::new();
        let mut midlet_icon = String::new();

        for (key, value) in &properties {
            match key.as_str() {
                "MIDlet-Icon" => icon = value.to_string(),
                "MIDlet-1" => {
                    let mut values = value.split(',');
                    if let Some(value) = values.next() {
                        name = value.trim().to_string();
                    }
                    if let Some(value) = values.next() {
                        midlet_icon = value.trim().to_string();
                    }
                    if let Some(value) = values.next() {
                        main_class_name = value.trim().to_string();
                    }
                }
                _ => {}
            }
        }

        if icon.is_empty() {
            icon = midlet_icon;
        }

        Self {
            name,
            main_class_name,
            icon,
            properties,
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::{boxed::Box, string::ToString, vec::Vec};
    use std::io::{Cursor, Write};

    use test_utils::TestPlatform;
    use wie_backend::{Emulator, Event, Instant, KeyCode, Options};
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::{J2MEDescriptor, J2MEEmulator, PacedKeys, STACK_ATTACK_II_FRAME_INTERVAL_MS};

    #[test]
    fn paced_short_tap_keeps_its_press_through_a_game_step() {
        let mut input = PacedKeys::new(STACK_ATTACK_II_FRAME_INTERVAL_MS as u64);
        let mut queued = Vec::new();
        input.enqueue(Event::Keydown(KeyCode::NUM0), |event| queued.push(event));
        input.enqueue(Event::Keyup(KeyCode::NUM0), |event| queued.push(event));
        input.after_tick(Instant::from_epoch_millis(1000), |event| queued.push(event));
        input.after_tick(Instant::from_epoch_millis(1110), |event| queued.push(event));
        assert!(matches!(queued.as_slice(), [Event::Keydown(KeyCode::NUM0)]));

        input.after_tick(Instant::from_epoch_millis(1111), |event| queued.push(event));
        assert!(matches!(queued.as_slice(), [Event::Keydown(KeyCode::NUM0), Event::Keyup(KeyCode::NUM0)]));
    }

    #[test]
    fn new_press_receives_pending_releases_in_order() {
        let mut input = PacedKeys::new(STACK_ATTACK_II_FRAME_INTERVAL_MS as u64);
        let mut queued = Vec::new();
        input.enqueue(Event::Keydown(KeyCode::LEFT), |event| queued.push(event));
        input.enqueue(Event::Keyup(KeyCode::LEFT), |event| queued.push(event));
        input.enqueue(Event::Keydown(KeyCode::RIGHT), |event| queued.push(event));
        assert!(matches!(
            queued.as_slice(),
            [Event::Keydown(KeyCode::LEFT), Event::Keyup(KeyCode::LEFT), Event::Keydown(KeyCode::RIGHT)]
        ));
    }

    #[test]
    fn jar_and_jad_use_midlet_name_for_storage() {
        let manifest = b"MIDlet-Name: My MIDlet Suite\nMIDlet-1: App title, , example.Main\n";
        for path in ["META-INF/MANIFEST.MF", "meta-inf/manifest.mf", "Meta-Inf/Manifest.Mf"] {
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            writer.start_file(path, SimpleFileOptions::default()).unwrap();
            writer.write_all(manifest).unwrap();
            let jar = writer.finish().unwrap().into_inner();
            let (title, _) = J2MEEmulator::jar_metadata(&jar).unwrap().unwrap();
            assert_eq!(title, "App title");

            for filename in ["original.jar", "renamed.jar"] {
                let emulator = J2MEEmulator::from_jar(Box::new(TestPlatform::new()), filename, jar.clone(), Default::default()).unwrap();
                assert_eq!(emulator.system.pid(), "App title");
                assert_eq!(emulator.system.aid(), "App title");
                let emulator = J2MEEmulator::from_jad_jar(
                    Box::new(TestPlatform::new()),
                    manifest.to_vec(),
                    filename.to_string(),
                    jar.clone(),
                    Default::default(),
                )
                .unwrap();
                assert_eq!(emulator.system.pid(), "App title");
                assert_eq!(emulator.system.aid(), "App title");
            }
        }
    }

    #[test]
    fn uses_the_original_display_profile_for_known_stack_attack_suites() {
        for (class, vendor, version, description, size, monochrome) in [
            ("StackAttack2", "Mobile Scope AG", "1.08", "", (101, 80), false),
            ("StackAttack2.StackAttack2", "Siemens AG", "1.01", "", (101, 64), true),
            ("StackAttack2.StackAttack2", "Siemens AG", "1.61 / SLG 01", "", (101, 64), true),
            ("StackAttackIso", "www.handy-games.com GmbH", "1.0", "", (132, 176), false),
            ("StackAttack4", "www.handy-games.com GmbH", "2.4", "LG3", (132, 176), false),
            ("StackAttack4", "www.handy-games.com GmbH", "2.5", "LG91", (320, 240), false),
            ("StackAttack2", "Another vendor", "1.08", "", (320, 240), false),
        ] {
            let jad = alloc::format!(
                "MIDlet-1: Stack Attack, , {class}\nMIDlet-Vendor: {vendor}\nMIDlet-Version: {version}\nMIDlet-Description: {description}\n"
            );
            let emulator = J2MEEmulator::from_jad_jar(
                Box::new(TestPlatform::new()),
                jad.into_bytes(),
                "game.jar".to_string(),
                Vec::new(),
                Default::default(),
            )
            .unwrap();
            let screen = emulator.system.platform().screen();
            assert_eq!((screen.width(), screen.height()), size);
            assert_eq!(emulator.is_monochrome(), monochrome);
        }
    }

    #[test]
    fn recognizes_the_monochrome_stack_attack_jar_without_jad_properties() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default()).unwrap();
        writer
            .write_all(b"MIDlet-Name: StackAttack2\nMIDlet-1: StackAttack2, , StackAttack2.StackAttack2\n")
            .unwrap();
        let jar = writer.finish().unwrap().into_inner();

        let emulator = J2MEEmulator::from_jar(Box::new(TestPlatform::new()), "game.jar", jar, Default::default()).unwrap();
        let screen = emulator.system.platform().screen();
        assert!(emulator.is_monochrome());
        assert_eq!((screen.width(), screen.height()), (101, 64));
    }

    #[test]
    fn catalog_variants_can_isolate_storage_without_changing_suite_name() {
        let jad = b"MIDlet-1: StackAttack2, , StackAttack2.StackAttack2\n";
        for storage_namespace in ["demo:mt50", "demo:m50-mt50"] {
            let emulator = J2MEEmulator::from_jad_jar(
                Box::new(TestPlatform::new()),
                jad.to_vec(),
                "game.jar".to_string(),
                Vec::new(),
                Options {
                    storage_namespace: Some(storage_namespace.to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(emulator.system.pid(), storage_namespace);
            assert_eq!(emulator.system.aid(), "StackAttack2");
        }
    }

    #[test]
    fn archive_uses_jad_when_the_jar_has_no_entry_point() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default()).unwrap();
        writer.write_all(b"Manifest-Version: 1.0\n").unwrap();
        let jar = writer.finish().unwrap().into_inner();
        assert!(J2MEEmulator::jar_metadata(&jar).unwrap().is_none());

        let jad = alloc::format!(
            "MIDlet-1: App title, , example.Main\nMIDlet-Jar-URL: https://example.com/download\nMIDlet-Jar-Size: {}\n",
            jar.len()
        );
        let mut files = [("app.jar".to_string(), jar), ("app.jad".to_string(), jad.into_bytes())]
            .into_iter()
            .collect();
        assert!(J2MEEmulator::loadable_archive(&files));
        assert_eq!(J2MEEmulator::archive_metadata(&files).unwrap().unwrap().0, "App title");
        files.insert("other.jar".to_string(), Vec::new());
        assert!(!J2MEEmulator::loadable_archive(&files));
    }

    #[test]
    fn parses_utf8_midlet_metadata() {
        let descriptor = J2MEDescriptor::parse(
            "Manifest-Version: 1.0\r\nMIDlet-Name: 모바일 앱\r\nMIDlet-Icon: /app.png\r\nMIDlet-1: 모바일 앱, /midlet.png, example.Main\r\n"
                .as_bytes(),
        );

        assert_eq!(descriptor.name, "모바일 앱");
        assert_eq!(descriptor.main_class_name, "example.Main");
        assert_eq!(descriptor.icon, "/app.png");
    }

    #[test]
    fn parses_midlet_icon_and_continued_manifest_value() {
        let descriptor =
            J2MEDescriptor::parse(b"MIDlet-Name: Boulder Dash\nMIDlet-1: Boulder Dash, icon.png, net.instantcom.boulderdash.BoulderDa\n shMIDlet\n");

        assert_eq!(descriptor.main_class_name, "net.instantcom.boulderdash.BoulderDashMIDlet");
        assert_eq!(descriptor.icon, "icon.png");
    }
}
