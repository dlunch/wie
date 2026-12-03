use core::{mem::size_of, pin::Pin, task::Poll};

use alloc::{borrow::ToOwned, boxed::Box, collections::BTreeMap, format, string::String, vec, vec::Vec};

use bytemuck::Zeroable;
use futures::future::poll_fn;
use jvm::{ClassInstance, Result as JvmResult, runtime::JavaLangString};
use wipi_types::ktf::mn::context::MnThreadContext;

use wie_backend::{DEFAULT_PHONE_NUMBER, Emulator, Event, NextTick, Options, Platform, System, TaskRunner, extract_zip};
use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::JvmSupport;
use wie_util::{Result, WieError, write_generic};

use crate::{
    adf::{ClientBin, ClientBinLayout, KtfAdf, archive_entries, archive_file, find_client_bin},
    database::PackagedDatabases,
    runtime::{KtfJvmSupport, KtfJvmThreadContext, MN_NATIVE_STACK_SIZE},
};

pub const IMAGE_BASE: u32 = 0x100000;

fn is_clet_mode(main_class_name: &str) -> bool {
    main_class_name == "Clet"
}

struct KtfTaskRunner {
    core: ArmCore,
    layout: ClientBinLayout,
}

#[async_trait::async_trait]
impl TaskRunner for KtfTaskRunner {
    async fn run(&self, mut future: Pin<Box<dyn Future<Output = Result<()>> + Send>>) -> Result<()> {
        let mut core = self.core.clone();
        type SetCurrentContext = fn(&mut ArmCore, u32) -> Result<()>;
        let (ptr_thread_context, context_size, frame_pointer, set_current_context): (_, _, _, SetCurrentContext) = match self.layout {
            ClientBinLayout::SelfRelocating => {
                let size = size_of::<KtfJvmThreadContext>() as u32;
                let ptr = Allocator::alloc(&mut core, size)?;
                write_generic(&mut core, ptr, KtfJvmThreadContext::zeroed())?;
                (ptr, size, 0, KtfJvmSupport::set_current_thread_context)
            }
            ClientBinLayout::Mn { .. } => {
                let size = MN_NATIVE_STACK_SIZE + size_of::<MnThreadContext>().next_multiple_of(8) as u32;
                let ptr = Allocator::alloc(&mut core, size)?;
                write_generic(
                    &mut core,
                    ptr,
                    MnThreadContext {
                        native_sp: (ptr + size) & !7,
                        class_base: IMAGE_BASE,
                        ..MnThreadContext::zeroed()
                    },
                )?;
                (ptr, size, ptr, KtfJvmSupport::set_current_mn_thread_context)
            }
        };

        let mut poll_core = self.core.clone();
        let result = self
            .core
            .run_in_thread_with_context(
                |context| context.fp = frame_pointer,
                move || {
                    poll_fn(move |context| {
                        let result = set_current_context(&mut poll_core, ptr_thread_context);
                        if let Err(error) = result {
                            return Poll::Ready(Err(error));
                        }

                        future.as_mut().poll(context)
                    })
                },
            )?
            .await;

        Allocator::free(&mut core, ptr_thread_context, context_size)?;

        result
    }
}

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
        if let Some((width, height)) = adf.display_size
            && let Err(error) = platform.screen().resize(width, height)
        {
            tracing::warn!("Ignoring unsupported display size {width}x{height}: {error}");
        }

        let jar_filename = format!("{}.jar", adf.aid);

        Self::load(
            platform,
            &jar_filename,
            adf,
            archive_entries(&files).chain(additional_archives.iter().flat_map(archive_entries)),
            options,
        )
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

        Self::load(platform, jar_filename, adf, [(jar_filename, &jar)], options)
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
        ClientBin::parse(&filename, client_bin)?;
        Ok(())
    }

    // Later files replace earlier ones that map to the same guest path.
    fn load<'a>(
        platform: Box<dyn Platform>,
        jar_filename: &str,
        adf: KtfAdf,
        files: impl IntoIterator<Item = (&'a str, &'a Vec<u8>)>,
        options: Options,
    ) -> Result<Self> {
        let phone_number = options.phone_number.clone().unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into());
        let mut core = ArmCore::new(options)?;
        let files = files.into_iter().collect::<Vec<_>>();
        let (_, jar) = files
            .iter()
            .rfind(|(path, _)| *path == jar_filename)
            .ok_or_else(|| WieError::FatalError(format!("Missing {jar_filename} in KTF archive")))?;
        let (filename, data) = find_client_bin(jar)?;
        let binary = ClientBin::parse(&filename, data)?;
        let system = System::new(
            platform,
            &adf.pid,
            &adf.aid,
            KtfTaskRunner {
                core: core.clone(),
                layout: binary.layout,
            },
        );

        let mut databases = PackagedDatabases::default();
        for (path, data) in files {
            databases.collect(path, data);
            system.filesystem().add_virtual(path, data.clone());
        }

        Allocator::init(&mut core)?;

        let mut core_clone = core.clone();
        let system_clone = system.clone();
        let jar_filename_clone = jar_filename.to_owned();
        system.spawn(async move || {
            databases.populate(&system_clone).await?;
            Self::start(&mut core_clone, &system_clone, jar_filename_clone, binary, adf, &phone_number).await
        });

        Ok(Self { core, system })
    }

    #[tracing::instrument(name = "start", skip_all)]
    async fn start(core: &mut ArmCore, system: &System, jar_filename: String, binary: ClientBin, adf: KtfAdf, phone_number: &str) -> Result<()> {
        let mut properties = vec![("wie.phoneNumber", phone_number)];
        if let Some(slvl) = &adf.slvl {
            properties.push(("wie.slvl", slvl));
        }
        let (jvm, class_loader) = KtfJvmSupport::init(core, system, Some((&jar_filename, binary)), &properties).await?;
        let clet_mode = is_clet_mode(&adf.mclass);

        if adf.mclass.is_empty() {
            return Err(WieError::FatalError("Main class not found".into()));
        }

        let main_class_name = adf.mclass.replace('.', "/");

        let result: JvmResult<()> = async {
            let main_class_name_java = JavaLangString::from_rust_string(&jvm, &main_class_name).await?;
            let _main_class: Box<dyn ClassInstance> = jvm
                .invoke_virtual(
                    &class_loader,
                    "net/wie/KtfClassLoader",
                    "loadClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    (main_class_name_java.clone(),),
                )
                .await?;

            let mut args_array = jvm.instantiate_array("Ljava/lang/String;", 1).await?;
            jvm.store_array(&mut args_array, 0, vec![main_class_name_java]).await?;
            jvm.invoke_static("org/kwis/msp/lcdui/Main", "main", "([Ljava/lang/String;)V", (args_array,))
                .await
        }
        .await;

        if let Err(x) = result {
            return Err(JvmSupport::to_wie_err(&jvm, x).await);
        }

        if clet_mode && let Err(x) = KtfJvmSupport::disable_midp_paint(&jvm).await {
            return Err(JvmSupport::to_wie_err(&jvm, x).await);
        }

        Ok(())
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
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
    use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

    use futures::FutureExt;
    use test_utils::{TestPlatform, TestPlatformEvent};
    use wie_backend::{Emulator, System, YieldFuture, extract_zip};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, WieError, read_generic};

    use super::{ClientBinLayout, IMAGE_BASE, KtfEmulator, KtfJvmSupport, KtfTaskRunner};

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
        let exited = Arc::new(AtomicBool::new(false));
        let guest_exit = exited.clone();
        let platform = TestPlatform::with_event_handler(move |event| {
            if matches!(event, TestPlatformEvent::Exit) {
                guest_exit.store(true, Ordering::Relaxed);
            }
        });
        let mut emulator = KtfEmulator::from_archive(Box::new(platform), archive, Vec::new(), Default::default())?;
        let system = emulator.system.clone();
        let repository = system.platform().database_repository();
        async {
            repository.create("existing", system.pid()).await;
            let mut existing = repository.open("existing", system.pid()).await;
            assert!(existing.set(1, &[9]).await);

            while !exited.load(Ordering::Relaxed) {
                emulator.tick()?;
            }
            assert!(repository.exists("empty", system.pid()).await);
            assert!(!repository.exists("short", system.pid()).await);
            assert_eq!(existing.get(1).await, Some(vec![9]));
            assert_eq!(existing.get(2).await, None);
            let save = repository.open("save", system.pid()).await;
            assert_eq!(save.get(1).await, Some(vec![1, 2]));
            assert_eq!(save.get(2).await, Some(vec![3, 4]));
            Ok(())
        }
        .now_or_never()
        .unwrap()
    }

    #[test]
    fn switches_jvm_thread_context_between_tasks() -> Result<()> {
        for layout in [
            ClientBinLayout::SelfRelocating,
            ClientBinLayout::Mn {
                image_offset: 0,
                got_start: 0,
            },
        ] {
            let mn = matches!(layout, ClientBinLayout::Mn { .. });
            let mut core = ArmCore::new(wie_backend::Options::default())?;
            Allocator::init(&mut core)?;

            if mn {
                core.map(IMAGE_BASE, size_of::<u32>() as u32)?;
                KtfJvmSupport::set_mn_thread_context_slot(&mut core, IMAGE_BASE)?;
            }
            let current_context = if mn {
                KtfJvmSupport::current_mn_thread_context
            } else {
                KtfJvmSupport::current_thread_context
            };
            let system = System::new(Box::new(TestPlatform::new()), "", "", KtfTaskRunner { core: core.clone(), layout });
            let contexts = Arc::new([AtomicU32::new(0), AtomicU32::new(0)]);
            let completed = Arc::new(AtomicUsize::new(0));

            for index in 0..2 {
                let core = core.clone();
                let contexts = contexts.clone();
                let completed = completed.clone();
                system.spawn(async move || {
                    let before = current_context(&core)?;
                    YieldFuture::new().await;
                    let after = current_context(&core)?;
                    if before != after {
                        return Err(WieError::FatalError("KTF JVM thread context changed while the task was suspended".into()));
                    }

                    if mn {
                        assert_eq!(core.save_context().fp, after);
                        assert_eq!(read_generic::<u32, _>(&core, IMAGE_BASE)?, after);
                    }
                    contexts[index].store(before, Ordering::Relaxed);
                    completed.fetch_add(1, Ordering::Relaxed);

                    Ok(())
                });
            }

            while completed.load(Ordering::Relaxed) != 2 {
                system.tick()?;
            }

            let first = contexts[0].load(Ordering::Relaxed);
            let second = contexts[1].load(Ordering::Relaxed);
            assert_ne!(first, 0);
            assert_ne!(second, 0);
            assert_ne!(first, second);
        }

        Ok(())
    }
}
