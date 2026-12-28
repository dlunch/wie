use alloc::{borrow::ToOwned, boxed::Box, collections::BTreeMap, format, string::String, sync::Arc, vec, vec::Vec};

use jvm::{ClassInstance, Result as JvmResult, runtime::JavaLangString};

use wie_backend::{DEFAULT_PHONE_NUMBER, Emulator, Event, NextTick, Options, Platform, StateDump, System, extract_zip};
use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::JvmSupport;
use wie_util::{Result, WieError};

use crate::{
    adf::{KtfAdf, archive_file, find_client_bin, strip_archive_prefix},
    database::PackagedDatabases,
    runtime::{
        KtfJvmSupport, KtfTaskRunner,
        image::{ClientBin, ClientBinLayout},
    },
};

pub struct KtfEmulator {
    core: ArmCore,
    system: System,
}

impl KtfEmulator {
    pub fn from_archive(
        platform: Box<dyn Platform>,
        files: BTreeMap<String, Vec<u8>>,
        additional_archives: Vec<BTreeMap<String, Vec<u8>>>,
        options: Options,
    ) -> Result<Self> {
        let adf = archive_file(&files, "__adf__").ok_or_else(|| WieError::FatalError("Missing __adf__ in KTF archive".into()))?;
        let adf = KtfAdf::parse(adf);

        tracing::info!("Loading app {}, pid {}, mclass {}", adf.aid, adf.pid, adf.mclass);
        if let Some((width, height)) = options.screen_size.or(adf.display_size)
            && let Err(error) = platform.screen().resize(width, height)
        {
            tracing::warn!("Ignoring unsupported display size {width}x{height}: {error}");
        }

        let jar_filename = format!("{}.jar", adf.aid);

        let files = files.into_iter().chain(additional_archives.into_iter().flatten()).map(|(path, data)| {
            let path = strip_archive_prefix(&path).map(str::to_owned).unwrap_or(path);
            (path, data)
        });
        Self::load(platform, &jar_filename, adf, files, options)
    }

    pub fn from_jar(platform: Box<dyn Platform>, jar_filename: &str, jar: Vec<u8>, pid: &str, aid: &str, options: Options) -> Result<Self> {
        // A standalone JAR has no ADF, so the MIDlet-1 attribute of its manifest names the entry point.
        // Manifest lines longer than 72 bytes continue on the next line after a leading space.
        let manifest = extract_zip(&jar)?
            .into_iter()
            .find(|(path, _)| path.eq_ignore_ascii_case("META-INF/MANIFEST.MF"))
            .map(|(_, data)| String::from_utf8_lossy(&data).replace("\r\n ", "").replace("\n ", ""))
            .unwrap_or_default();
        let mclass = manifest
            .lines()
            .find_map(|line| line.strip_prefix("MIDlet-1:")?.split(',').nth(2))
            .unwrap_or_default()
            .trim()
            .to_owned();

        let adf = KtfAdf {
            name: String::new(),
            aid: aid.to_owned(),
            pid: pid.to_owned(),
            mclass,
            display_size: None,
            slvl: None,
        };

        Self::load(platform, jar_filename, adf, [(jar_filename.to_owned(), jar)], options)
    }

    pub fn loadable_archive(files: &BTreeMap<String, Vec<u8>>) -> bool {
        archive_file(files, "__adf__").is_some()
    }

    pub fn archive_title(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        let title = KtfAdf::parse(archive_file(files, "__adf__")?).name;
        (!title.is_empty()).then_some(title)
    }

    pub fn archive_id(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        let id = KtfAdf::parse(archive_file(files, "__adf__")?).pid;
        (!id.is_empty()).then_some(id)
    }

    pub fn archive_icon(files: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
        archive_file(files, "big.icon").cloned()
    }

    pub fn loadable_jar(jar: &[u8]) -> bool {
        find_client_bin(jar).is_ok()
    }

    pub fn validate_archive(files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
        let adf = archive_file(files, "__adf__").ok_or_else(|| WieError::FatalError("Missing __adf__ in KTF archive".into()))?;
        let jar_filename = format!("{}.jar", KtfAdf::parse(adf).aid);
        let jar = archive_file(files, &jar_filename).ok_or_else(|| WieError::FatalError(format!("Missing {jar_filename} in KTF archive")))?;
        Self::validate_jar(jar)
    }

    pub fn validate_jar(jar: &[u8]) -> Result<()> {
        let (filename, client_bin) = find_client_bin(jar)?;
        ClientBin::probe(&filename, &client_bin)?;
        Ok(())
    }

    // Later files replace earlier ones that map to the same guest path.
    fn load(
        platform: Box<dyn Platform>,
        jar_filename: &str,
        adf: KtfAdf,
        files: impl IntoIterator<Item = (String, Vec<u8>)>,
        options: Options,
    ) -> Result<Self> {
        let phone_number = options.phone_number.clone().unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into());
        let mut core = ArmCore::new(options)?;
        let files = files.into_iter().collect::<Vec<_>>();
        let (_, jar) = files
            .iter()
            .rfind(|(path, _)| path == jar_filename)
            .ok_or_else(|| WieError::FatalError(format!("Missing {jar_filename} in KTF archive")))?;
        let (filename, data) = find_client_bin(jar)?;
        let layout = ClientBin::probe(&filename, &data)?;
        let system = System::new(platform, &adf.pid, &adf.aid, KtfTaskRunner { core: core.clone(), layout });

        let mut databases = PackagedDatabases::default();
        for (path, data) in files {
            databases.collect(&path, &data);
            system.filesystem().add_virtual(&path, data);
        }

        Allocator::init(&mut core)?;

        let mut core_clone = core.clone();
        let system_clone = system.clone();
        let jar_filename_clone = jar_filename.to_owned();
        system.spawn(async move || {
            databases.populate(&system_clone).await?;
            Self::start(&mut core_clone, &system_clone, jar_filename_clone, layout, adf, &phone_number).await
        });

        Ok(Self { core, system })
    }

    #[tracing::instrument(name = "start", skip_all)]
    async fn start(
        core: &mut ArmCore,
        system: &System,
        jar_filename: String,
        layout: ClientBinLayout,
        adf: KtfAdf,
        phone_number: &str,
    ) -> Result<()> {
        let mut properties = vec![("wie.phoneNumber", phone_number)];
        if let Some(slvl) = &adf.slvl {
            properties.push(("wie.slvl", slvl));
        }
        let (jvm, class_loader) = KtfJvmSupport::init(core, system, Some((&jar_filename, layout)), &properties).await?;

        if adf.mclass.is_empty() {
            return Err(WieError::FatalError("Main class not found".into()));
        }

        let main_class_name = adf.mclass.replace('.', "/");

        let result: JvmResult<()> = async {
            let main_class_name_java = JavaLangString::from_rust_string(&jvm, &main_class_name).await?;
            let _main_class: Arc<dyn ClassInstance> = jvm
                .invoke_virtual(
                    &class_loader,
                    "net/wie/KtfClassLoader",
                    "loadClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    (main_class_name_java.clone(),),
                )
                .await?;

            let args_array = jvm.instantiate_array("Ljava/lang/String;", 1).await?;
            jvm.store_array(&args_array, 0, vec![main_class_name_java]).await?;
            let entry = if adf.mclass == "Clet" { "startClet" } else { "main" };
            jvm.invoke_static("org/kwis/msp/lcdui/Main", entry, "([Ljava/lang/String;)V", (args_array,))
                .await
        }
        .await;

        if let Err(x) = result {
            return Err(JvmSupport::to_wie_err(&jvm, x).await);
        }

        // The startup task ends here, and a task that stays attached counts as a live Java thread.
        jvm.detach_thread().unwrap();

        Ok(())
    }
}

impl Drop for KtfEmulator {
    fn drop(&mut self) {
        self.system.shutdown();
        self.core.unregister_svc_handlers();
    }
}

impl Emulator for KtfEmulator {
    fn is_preparing(&self) -> bool {
        self.core.is_preparing()
    }

    fn handle_event(&mut self, event: Event) {
        self.system.event_queue().push(event)
    }

    fn tick(&mut self) -> Result<NextTick> {
        self.system.tick()
    }

    fn take_state_dump(&mut self) -> Option<StateDump> {
        self.core.take_fault_dump()
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};

    use futures::FutureExt;
    use test_utils::TestPlatform;
    use wie_backend::{Emulator, Event, Instant, NextTick, extract_zip};
    use wie_util::Result;

    use super::KtfEmulator;

    #[test]
    fn packaged_database_records_at_startup() -> Result<()> {
        let mut archive = extract_zip(include_bytes!("../tests/data/helloworld_ktf.zip"))?;
        let index = [b"qtpdb".as_slice(), &2u32.to_be_bytes(), &2u32.to_be_bytes(), &[0; 32]].concat();
        archive.insert("P/save.idx".into(), index.clone());
        archive.insert("P/save.db".into(), vec![1, 2, 3, 4]);
        archive.insert("P/short.idx".into(), index.clone());
        archive.insert("P/short.db".into(), vec![1, 2]);
        archive.insert("P/existing.idx".into(), index);
        archive.insert("P/existing.db".into(), vec![1, 2, 3, 4]);
        archive.insert("P/empty.idx".into(), [b"qtpdb".as_slice(), &2u32.to_be_bytes(), &[0; 36]].concat());
        let mut emulator = KtfEmulator::from_archive(Box::new(TestPlatform::new()), archive, Vec::new(), Default::default())?;
        let system = emulator.system.clone();
        let repository = system.platform().database_repository();
        async {
            repository.create("existing", system.pid()).await?;
            let mut existing = repository.open("existing", system.pid()).await?;
            existing.set(1, &[9]).await?;

            while !matches!(emulator.tick()?, NextTick::Exited) {}
            assert!(repository.exists("empty", system.pid()).await?);
            assert!(!repository.exists("short", system.pid()).await?);
            assert_eq!(existing.get(1).await?, Some(vec![9]));
            assert_eq!(existing.get(2).await?, None);
            let save = repository.open("save", system.pid()).await?;
            assert_eq!(save.get(1).await?, Some(vec![1, 2]));
            assert_eq!(save.get(2).await?, Some(vec![3, 4]));
            Ok(())
        }
        .now_or_never()
        .unwrap()
    }

    #[test]
    fn dropping_the_emulator_releases_the_app() -> Result<()> {
        let archive = extract_zip(include_bytes!("../tests/data/helloworld_ktf.zip"))?;
        let platform_alive = Arc::new(());
        let platform_reference = platform_alive.clone();
        let platform = TestPlatform::with_stdout_handler(move |_| {
            let _ = &platform_reference;
        });
        let mut emulator = KtfEmulator::from_archive(Box::new(platform), archive, Vec::new(), Default::default())?;
        while !matches!(emulator.tick()?, NextTick::Exited) {}
        let timer_system = emulator.system.clone();
        emulator
            .system
            .event_queue()
            .push(Event::timer(Instant::from_epoch_millis(u64::MAX), move || async move {
                timer_system.exit();
                Ok(())
            }));

        drop(emulator);
        assert_eq!(Arc::strong_count(&platform_alive), 1);
        Ok(())
    }
}
