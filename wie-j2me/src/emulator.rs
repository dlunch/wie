use alloc::{
    boxed::Box,
    collections::{btree_map::BTreeMap, btree_set::BTreeSet},
    format, str,
    string::{String, ToString},
    vec::Vec,
};

use jvm::{Result as JvmResult, runtime::JavaLangString};

use wie_backend::{
    DEFAULT_PHONE_NUMBER, DefaultTaskRunner, Emulator, Event, J2meKeypad, NextTick, Options, Platform, StateDump, System, extract_zip,
};
use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation, WieJavaClassProto};
use wie_midp::classes::{
    javax::microedition::lcdui::{Canvas, Image},
    net::wie::MIDPKeyCode,
};
use wie_util::{Result, WieError};

pub struct J2MESuite {
    jar_filename: String,
    jar: Vec<u8>,
    descriptor: J2MEDescriptor,
}

impl J2MESuite {
    pub fn jar_metadata(jar: &[u8]) -> Result<Option<(String, Option<Vec<u8>>)>> {
        let files = extract_zip(jar)?;
        let Some((_, manifest)) = files.iter().find(|(path, _)| path.eq_ignore_ascii_case("META-INF/MANIFEST.MF")) else {
            return Ok(None);
        };
        let descriptor = J2MEDescriptor::parse(manifest);
        if descriptor.name.is_empty() || descriptor.main_class_name.is_empty() {
            return Ok(None);
        }

        let icon = if descriptor.icon.is_empty() {
            None
        } else {
            files.get(descriptor.icon.trim_start_matches('/')).cloned()
        };

        Ok(Some((descriptor.name, icon)))
    }

    /// Whether an archive holds a MIDlet suite: a descriptor (JAD) and its JAR.
    pub fn loadable_archive(files: &BTreeMap<String, Vec<u8>>) -> bool {
        Self::archive_entry(files, ".jad").is_some() && Self::archive_entry(files, ".jar").is_some()
    }

    pub fn archive_title(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        let descriptor = Self::suite_descriptor(Self::archive_entry(files, ".jad")?.1, Self::archive_entry(files, ".jar")?.1);

        (!descriptor.name.is_empty()).then_some(descriptor.name)
    }

    pub fn archive_icon(files: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
        let jar = Self::archive_entry(files, ".jar")?.1;
        let descriptor = Self::suite_descriptor(Self::archive_entry(files, ".jad")?.1, jar);
        if descriptor.icon.is_empty() {
            return None;
        }

        extract_zip(jar).ok()?.get(descriptor.icon.trim_start_matches('/')).cloned()
    }

    /// The attributes of a suite: those of the JAR manifest, overridden by the descriptor's, as MIDP
    /// combines them. A descriptor may leave out the MIDlet-1 entry the manifest has.
    fn suite_descriptor(jad: &[u8], jar: &[u8]) -> J2MEDescriptor {
        let mut properties = extract_zip(jar)
            .ok()
            .and_then(|files| {
                files
                    .into_iter()
                    .find(|(path, _)| path.eq_ignore_ascii_case("META-INF/MANIFEST.MF"))
                    .map(|(_, manifest)| J2MEDescriptor::parse(&manifest).properties)
            })
            .unwrap_or_default();
        properties.extend(J2MEDescriptor::parse(jad).properties);

        J2MEDescriptor::from_properties(properties)
    }

    pub fn from_archive(files: BTreeMap<String, Vec<u8>>) -> Result<Self> {
        let (Some((_, jad)), Some((jar_filename, jar))) = (Self::archive_entry(&files, ".jad"), Self::archive_entry(&files, ".jar")) else {
            return Err(WieError::FatalError("JAD or JAR not found in archive".into()));
        };

        Ok(Self::from_jad_jar(jad, jar_filename.clone(), jar.clone()))
    }

    fn archive_entry<'a>(files: &'a BTreeMap<String, Vec<u8>>, extension: &str) -> Option<(&'a String, &'a Vec<u8>)> {
        files.iter().find(|(path, _)| path.to_ascii_lowercase().ends_with(extension))
    }

    pub fn from_jad_jar(jad: &[u8], jar_filename: String, jar: Vec<u8>) -> Self {
        let descriptor = Self::suite_descriptor(jad, &jar);
        Self {
            jar_filename,
            jar,
            descriptor,
        }
    }

    pub fn from_jar(jar_filename: String, jar: Vec<u8>) -> Result<Self> {
        let contents = extract_zip(&jar)?;
        let (_, manifest) = contents
            .iter()
            .find(|(path, _)| path.eq_ignore_ascii_case("META-INF/MANIFEST.MF"))
            .ok_or_else(|| WieError::FatalError("JAR manifest not found".into()))?;
        let descriptor = J2MEDescriptor::parse(manifest);
        Ok(Self {
            jar_filename,
            jar,
            descriptor,
        })
    }

    pub fn property(&self, key: &str) -> Option<&str> {
        self.descriptor.properties.get(key).map(String::as_str)
    }
}

pub struct J2MEEmulator {
    system: System,
    jar_filename: String,
}

impl J2MEEmulator {
    pub fn new(platform: Box<dyn Platform>, suite: J2MESuite, options: Options) -> Result<Self> {
        let J2MESuite {
            jar_filename,
            jar,
            descriptor,
        } = suite;
        if descriptor.name.is_empty() || descriptor.main_class_name.is_empty() {
            return Err(WieError::FatalError("MIDlet-1 name or main class not found".into()));
        }
        if let Some((width, height)) = options.screen_size {
            platform.screen().resize(width, height)?;
        }
        // Unlike any handset, the emulator offers every vendor's API at once. A suite that bundles its own copy
        // of a vendor class was built for a handset without that API, where its copy is the one that runs, so
        // the copy replaces the built-in class. CLDC keeps java.* and javax.microedition.* with the platform.
        let suite_entries = extract_zip(&jar)?.into_keys().collect::<BTreeSet<_>>();
        let vendor_protos = wie_midp_vendor::get_protos()
            .into_iter()
            .filter(|proto| !suite_entries.contains(&format!("{}.class", proto.name)))
            .collect::<Box<[_]>>();

        let system = System::new(platform, &descriptor.name, &descriptor.name, DefaultTaskRunner);
        system.filesystem().add_virtual(&jar_filename, jar);

        let system_clone = system.clone();
        let jar_filename_clone = jar_filename.clone();
        let phone_number = options.phone_number.unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into());
        let encoding = options.j2me_encoding.unwrap_or_else(|| "ISO-8859-1".into());

        system.spawn(async move || {
            Self::do_start(
                &system_clone,
                jar_filename_clone,
                vendor_protos,
                descriptor,
                &phone_number,
                &encoding,
                options.j2me_keypad,
            )
            .await
        });

        Ok(J2MEEmulator { system, jar_filename })
    }

    #[tracing::instrument(name = "start", skip_all)]
    async fn do_start(
        system: &System,
        jar_filename: String,
        vendor_protos: Box<[WieJavaClassProto]>,
        descriptor: J2MEDescriptor,
        phone_number: &str,
        encoding: &str,
        keypad: Option<J2meKeypad>,
    ) -> Result<()> {
        let properties = descriptor
            .properties
            .into_iter()
            .map(|(k, v)| (format!("wie.appProperty.{k}"), v))
            .collect::<Vec<_>>();
        let properties = [
            ("microedition.platform", "wie"),
            ("microedition.configuration", "CLDC-1.1"),
            ("microedition.profiles", "MIDP-2.0"),
            ("microedition.m3g.version", "1.1"),
            ("microedition.encoding", encoding),
            ("file.encoding", encoding),
            ("microedition.locale", "en"),
            ("wie.phoneNumber", phone_number),
        ]
        .into_iter()
        .chain(properties.iter().map(|(k, v)| (k.as_ref(), v.as_ref())))
        .collect::<Vec<_>>();

        let protos = [wie_midp::get_protos().into(), vendor_protos, wie_m3g::get_protos().into()];
        let jvm = JvmSupport::new_jvm(system, Some(&jar_filename), Box::new(protos), &properties, RustJavaJvmImplementation).await?;
        if let Err(error) = Canvas::set_key_codes(&jvm, key_codes(keypad)).await {
            return Err(JvmSupport::to_wie_err(&jvm, error).await);
        }
        if let Err(error) = Image::set_graphics_class(&jvm, "mmpp/microedition/lcdui/GraphicsX").await {
            return Err(JvmSupport::to_wie_err(&jvm, error).await);
        }

        let main_class_name = descriptor.main_class_name.replace('.', "/");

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

        // The startup task ends here, and a task that stays attached counts as a live Java thread.
        jvm.detach_thread().unwrap();

        Ok(())
    }
}

impl Drop for J2MEEmulator {
    fn drop(&mut self) {
        self.system.shutdown();
    }
}

fn key_codes(keypad: Option<J2meKeypad>) -> impl Iterator<Item = (MIDPKeyCode, i32)> {
    let keys = match keypad {
        Some(J2meKeypad::Siemens) => [
            (MIDPKeyCode::UP, -59),
            (MIDPKeyCode::DOWN, -60),
            (MIDPKeyCode::LEFT, -61),
            (MIDPKeyCode::RIGHT, -62),
            (MIDPKeyCode::FIRE, -26),
            (MIDPKeyCode::LEFT_SOFT_KEY, -1),
            (MIDPKeyCode::RIGHT_SOFT_KEY, -4),
        ],
        Some(J2meKeypad::Standard) | None => [
            (MIDPKeyCode::UP, -1),
            (MIDPKeyCode::DOWN, -2),
            (MIDPKeyCode::LEFT, -3),
            (MIDPKeyCode::RIGHT, -4),
            (MIDPKeyCode::FIRE, -5),
            (MIDPKeyCode::LEFT_SOFT_KEY, -6),
            (MIDPKeyCode::RIGHT_SOFT_KEY, -7),
        ],
    };
    keys.into_iter()
        .chain([(MIDPKeyCode::CLEAR, -8), (MIDPKeyCode::CALL, -10), (MIDPKeyCode::HANGUP, -11)])
}

impl Emulator for J2MEEmulator {
    fn is_preparing(&self) -> bool {
        false
    }

    fn handle_event(&mut self, event: Event) {
        self.system.event_queue().push(event)
    }

    fn tick(&mut self) -> Result<NextTick> {
        self.system.tick()
    }

    fn take_state_dump(&mut self) -> Option<StateDump> {
        Some(StateDump {
            filename: "app.jar",
            data: self.system.filesystem().read_virtual(&self.jar_filename)?,
        })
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

    use alloc::{boxed::Box, collections::BTreeMap, string::ToString, vec, vec::Vec};
    use std::io::{Cursor, Write};

    use test_utils::{TestPlatform, run_jvm_test};
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::{Canvas, J2MEDescriptor, J2MEEmulator, J2MESuite, J2meKeypad, MIDPKeyCode, key_codes};

    #[test]
    fn siemens_keypad_maps_navigation_and_soft_keys() -> wie_util::Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into()]), |jvm| async move {
            Canvas::set_key_codes(&jvm, key_codes(Some(J2meKeypad::Siemens))).await?;
            assert!(matches!(Canvas::key_from_code(&jvm, -59).await?, Some(MIDPKeyCode::UP)));
            assert!(matches!(Canvas::key_from_code(&jvm, -60).await?, Some(MIDPKeyCode::DOWN)));
            assert!(matches!(Canvas::key_from_code(&jvm, -61).await?, Some(MIDPKeyCode::LEFT)));
            assert!(matches!(Canvas::key_from_code(&jvm, -62).await?, Some(MIDPKeyCode::RIGHT)));
            assert!(matches!(Canvas::key_from_code(&jvm, -26).await?, Some(MIDPKeyCode::FIRE)));
            assert!(matches!(Canvas::key_from_code(&jvm, -1).await?, Some(MIDPKeyCode::LEFT_SOFT_KEY)));
            assert!(matches!(Canvas::key_from_code(&jvm, -4).await?, Some(MIDPKeyCode::RIGHT_SOFT_KEY)));

            Canvas::set_key_codes(&jvm, key_codes(None)).await?;
            assert!(matches!(Canvas::key_from_code(&jvm, -4).await?, Some(MIDPKeyCode::RIGHT)));
            assert!(matches!(Canvas::key_from_code(&jvm, -7).await?, Some(MIDPKeyCode::RIGHT_SOFT_KEY)));
            assert!(Canvas::key_from_code(&jvm, -62).await?.is_none());
            Ok(())
        })
    }

    #[test]
    fn jar_and_jad_use_midlet_name_for_storage() {
        let manifest = b"MIDlet-Name: My MIDlet Suite\nMIDlet-1: App title, , example.Main\n";
        for path in ["META-INF/MANIFEST.MF", "meta-inf/manifest.mf", "Meta-Inf/Manifest.Mf"] {
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            writer.start_file(path, SimpleFileOptions::default()).unwrap();
            writer.write_all(manifest).unwrap();
            let jar = writer.finish().unwrap().into_inner();
            let (title, _) = J2MESuite::jar_metadata(&jar).unwrap().unwrap();
            assert_eq!(title, "App title");

            for filename in ["original.jar", "renamed.jar"] {
                let suite = J2MESuite::from_jar(filename.to_string(), jar.clone()).unwrap();
                let emulator = J2MEEmulator::new(Box::new(TestPlatform::new()), suite, Default::default()).unwrap();
                assert_eq!(emulator.system.pid(), "App title");
                assert_eq!(emulator.system.aid(), "App title");
                let suite = J2MESuite::from_jad_jar(manifest, filename.to_string(), jar.clone());
                let emulator = J2MEEmulator::new(Box::new(TestPlatform::new()), suite, Default::default()).unwrap();
                assert_eq!(emulator.system.pid(), "App title");
                assert_eq!(emulator.system.aid(), "App title");
            }
        }
    }

    #[test]
    fn archive_with_descriptor_and_jar_loads_as_a_suite() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default()).unwrap();
        writer.write_all(b"MIDlet-1: Suite, /icon.png, example.Main\n").unwrap();
        writer.start_file("icon.png", SimpleFileOptions::default()).unwrap();
        writer.write_all(&[1, 2, 3]).unwrap();
        let jar = writer.finish().unwrap().into_inner();
        let jad = b"MIDlet-Name: Suite\nMIDlet-1: Suite, /icon.png, example.Main\nMIDlet-Jar-URL: 7.jar\n".to_vec();

        let files = BTreeMap::from([("DESC.jad".to_string(), jad), ("7.jar".to_string(), jar.clone())]);
        assert!(J2MESuite::loadable_archive(&files));
        assert_eq!(J2MESuite::archive_title(&files).as_deref(), Some("Suite"));
        assert_eq!(J2MESuite::archive_icon(&files), Some(vec![1, 2, 3]));
        let suite = J2MESuite::from_archive(files).unwrap();
        let emulator = J2MEEmulator::new(Box::new(TestPlatform::new()), suite, Default::default()).unwrap();
        assert_eq!(emulator.system.pid(), "Suite");

        // A descriptor without MIDlet-1 takes it from the manifest; its own attributes still win.
        let jad = b"MIDlet-Name: Renamed\nMIDlet-Icon: /missing.png\n".to_vec();
        let files = BTreeMap::from([("DESC.jad".to_string(), jad), ("7.jar".to_string(), jar.clone())]);
        assert_eq!(J2MESuite::archive_title(&files).as_deref(), Some("Suite"));
        assert_eq!(J2MESuite::archive_icon(&files), None);
        let suite = J2MESuite::from_archive(files).unwrap();
        let emulator = J2MEEmulator::new(Box::new(TestPlatform::new()), suite, Default::default()).unwrap();
        assert_eq!(emulator.system.pid(), "Suite");

        let jar_only = BTreeMap::from([("7.jar".to_string(), jar)]);
        assert!(!J2MESuite::loadable_archive(&jar_only));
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
