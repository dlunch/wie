use core::{pin::Pin, task::Poll};

use alloc::{
    borrow::ToOwned,
    boxed::Box,
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

use encoding_rs::EUC_KR;
use futures::future::poll_fn;
use jvm::{
    JavaError,
    runtime::{JavaIoInputStream, JavaLangClassLoader},
};

use wie_backend::{DEFAULT_PHONE_NUMBER, Emulator, Event, NextTick, Options, Platform, StateDump, System, TaskRunner, extract_zip};
use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::JvmSupport;
use wie_util::{Result, WieError, write_generic};

use crate::runtime::{LgtJvmSupport, SUPPORT_CONTEXT_BASE, exception, init::load_native};

struct LgtTaskRunner {
    core: ArmCore,
}

#[async_trait::async_trait]
impl TaskRunner for LgtTaskRunner {
    async fn run(&self, mut future: Pin<Box<dyn Future<Output = Result<()>> + Send>>) -> Result<()> {
        let mut core = self.core.clone();
        let ptr_context = exception::init(&mut core)?;
        let mut poll_core = core.clone();
        let result = core
            .run_in_thread(move || {
                poll_fn(move |context| {
                    if let Err(error) = write_generic(&mut poll_core, SUPPORT_CONTEXT_BASE, ptr_context) {
                        return Poll::Ready(Err(error));
                    }
                    future.as_mut().poll(context)
                })
            })?
            .await;

        exception::destroy(&mut core, ptr_context)?;
        result
    }
}

pub struct LgtEmulator {
    core: ArmCore,
    system: System,
}

impl LgtEmulator {
    pub fn from_archive(
        platform: Box<dyn Platform>,
        files: BTreeMap<String, Vec<u8>>,
        additional_archives: Vec<BTreeMap<String, Vec<u8>>>,
        options: Options,
    ) -> Result<Self> {
        let app_info = files
            .get("app_info")
            .ok_or_else(|| WieError::FatalError("Missing app_info in LGT archive".into()))?;
        let app_info = LgtAppInfo::parse(app_info);

        tracing::info!("Loading app {}, pid {}, mclass {}", app_info.aid, app_info.pid, app_info.mclass);

        let jar_filename = files
            .iter()
            .find_map(|(filename, data)| (filename.ends_with(".jar") && Self::loadable_jar(data)).then_some(filename))
            .ok_or_else(|| WieError::FatalError("Missing LGT application JAR containing binary.mod".into()))?;

        Self::load(
            platform,
            jar_filename,
            app_info,
            files.iter().chain(additional_archives.iter().flatten()),
            options,
        )
    }

    pub fn from_jar(
        platform: Box<dyn Platform>,
        jar_filename: &str,
        jar: Vec<u8>,
        pid: &str,
        aid: &str,
        main_class_name: Option<String>,
        options: Options,
    ) -> Result<Self> {
        let files = [(jar_filename.to_owned(), jar)].into_iter().collect::<BTreeMap<_, _>>();

        let app_info = LgtAppInfo {
            name: String::new(),
            aid: aid.to_owned(),
            pid: pid.to_owned(),
            mclass: main_class_name.unwrap_or_default(),
            slvl: None,
        };

        Self::load(platform, jar_filename, app_info, &files, options)
    }

    pub fn loadable_archive(files: &BTreeMap<String, Vec<u8>>) -> bool {
        files.contains_key("app_info")
    }

    pub fn archive_title(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        let title = LgtAppInfo::parse(files.get("app_info")?).name;
        (!title.is_empty()).then_some(title)
    }

    pub fn archive_id(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        let id = LgtAppInfo::parse(files.get("app_info")?).pid;
        (!id.is_empty()).then_some(id)
    }

    pub fn archive_icon(files: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
        files.get("big.png").cloned()
    }

    pub fn loadable_jar(jar: &[u8]) -> bool {
        let Ok(files) = extract_zip(jar) else {
            return false;
        };

        files.contains_key("binary.mod")
    }

    // Later files replace earlier ones that map to the same guest path.
    fn load<'a>(
        platform: Box<dyn Platform>,
        jar_filename: &str,
        app_info: LgtAppInfo,
        files: impl IntoIterator<Item = (&'a String, &'a Vec<u8>)>,
        options: Options,
    ) -> Result<Self> {
        let phone_number = options.phone_number.clone().unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into());
        let mut core = ArmCore::new(options)?;
        let system = System::new(platform, &app_info.pid, &app_info.aid, LgtTaskRunner { core: core.clone() });

        for (filename, data) in files {
            let filename = filename.trim_start_matches("P/");
            system.filesystem().add_virtual(filename, data.clone())
        }

        Allocator::init(&mut core)?;

        let mut core_clone = core.clone();
        let system_clone = system.clone();
        // The filesystem keys above drop the `P/` prefix, so the classpath name must drop it
        // the same way, or an entrypoint stored as `P/<name>.jar` names an entry that does not exist.
        let jar_filename = jar_filename.trim_start_matches("P/").to_owned();

        system.spawn(async move || Self::do_start(&mut core_clone, &system_clone, jar_filename, app_info, &phone_number).await);

        Ok(Self { core, system })
    }

    #[tracing::instrument(name = "start", skip_all)]
    async fn do_start(core: &mut ArmCore, system: &System, jar_filename: String, app_info: LgtAppInfo, phone_number: &str) -> Result<()> {
        let mut properties = vec![("wie.phoneNumber", phone_number)];
        if let Some(slvl) = &app_info.slvl {
            properties.push(("wie.slvl", slvl));
        }
        let jvm = LgtJvmSupport::init(core, system, Some(&jar_filename), &properties).await?;

        let class_loader = match JavaLangClassLoader::get_system_class_loader(&jvm).await {
            Ok(class_loader) => class_loader,
            Err(error) => return Err(JvmSupport::to_wie_err(&jvm, error).await),
        };
        let stream = match JavaLangClassLoader::get_resource_as_stream(&jvm, &class_loader, "binary.mod").await {
            Ok(Some(stream)) => stream,
            Ok(None) => return Err(WieError::FatalError(format!("Missing binary.mod in {jar_filename}"))),
            Err(error) => return Err(JvmSupport::to_wie_err(&jvm, error).await),
        };

        let binary_mod = match JavaIoInputStream::read_until_end(&jvm, &stream).await {
            Ok(binary_mod) => binary_mod,
            Err(error) => return Err(JvmSupport::to_wie_err(&jvm, error).await),
        };

        if let Err(error) = load_native(core, system, &jvm, &jar_filename, &binary_mod).await {
            return Err(match error {
                WieError::JavaException(ptr_exception) => {
                    let exception = LgtJvmSupport::class_instance_from_raw(core, ptr_exception)?;
                    JvmSupport::to_wie_err(&jvm, JavaError::JavaException(exception)).await
                }
                error => error,
            });
        }

        // The startup task ends here, and a task that stays attached counts as a live Java thread.
        jvm.detach_thread().unwrap();

        Ok(())
    }
}

impl Drop for LgtEmulator {
    fn drop(&mut self) {
        self.system.shutdown();
        self.core.unregister_svc_handlers();
    }
}

impl Emulator for LgtEmulator {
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

// almost similar to KtfAdf.. can we merge these?
struct LgtAppInfo {
    name: String,
    aid: String,
    pid: String,
    mclass: String,
    slvl: Option<String>,
}

impl LgtAppInfo {
    pub fn parse(data: &[u8]) -> Self {
        let mut name = String::new();
        let mut aid = String::new();
        let mut pid = String::new();
        let mut mclass = String::new();
        let mut slvl = None;

        let mut lines = data.split(|x| *x == b'\n');

        for line in &mut lines {
            if line.starts_with(b"Name:") {
                name = EUC_KR.decode(&line[5..]).0.trim().to_string();
            } else if line.starts_with(b"AID:") {
                aid = String::from_utf8_lossy(&line[4..]).trim().into();
            } else if line.starts_with(b"PID:") {
                pid = String::from_utf8_lossy(&line[4..]).trim().into();
            } else if line.starts_with(b"MClass:") {
                mclass = String::from_utf8_lossy(&line[7..]).trim().into();
            } else if line.starts_with(b"SLvl:") {
                slvl = Some(String::from_utf8_lossy(&line[5..]).trim().into());
            }
        }

        Self {
            name,
            aid,
            pid,
            mclass,
            slvl,
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;
    use core::task::{Context, Poll, Waker};

    use wie_backend::{TaskRunner, YieldFuture};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::Result;

    use crate::runtime::exception::{pending, pop, push, unwind};

    use super::{LgtAppInfo, LgtTaskRunner};

    #[test]
    fn exception_frames_are_restored_per_thread() -> Result<()> {
        let mut core = ArmCore::new(wie_backend::Options::default())?;
        Allocator::init(&mut core)?;
        let runner = LgtTaskRunner { core: core.clone() };

        let mut threads = [0x4001, 0x5001].map(|resume| {
            let mut thread_core = core.clone();
            runner.run(Box::pin(async move {
                let mut context = thread_core.save_context();
                context.r4 = resume;
                context.lr = resume;
                thread_core.restore_context(&context);
                push(&mut thread_core)?;
                push(&mut thread_core)?;
                YieldFuture::new().await;

                let stack = context.sp;
                context.r4 = 0;
                context.lr = 0;
                thread_core.restore_context(&context);
                assert_eq!(unwind(&mut thread_core, resume)?, Some(resume));
                let restored = thread_core.save_context();
                assert_eq!(restored.r4, resume);
                assert_eq!(restored.sp, stack);
                assert_eq!(restored.pc, resume & !1);
                YieldFuture::new().await;
                assert_eq!(pending(&thread_core)?, resume);

                pop(&mut thread_core)?;
                assert_eq!(pending(&thread_core)?, 0);
                assert_eq!(unwind(&mut thread_core, 0x5678)?, None);
                Ok(())
            }))
        });
        let mut context = Context::from_waker(Waker::noop());
        for thread in &mut threads {
            assert!(thread.as_mut().poll(&mut context).is_pending());
        }
        for thread in &mut threads {
            assert!(thread.as_mut().poll(&mut context).is_pending());
        }
        for thread in &mut threads {
            assert!(matches!(thread.as_mut().poll(&mut context), Poll::Ready(Ok(()))));
        }

        Ok(())
    }

    #[test]
    fn parse_app_info_name() {
        let app_info =
            LgtAppInfo::parse(b"PID:pid\r\nAID:aid\r\nName:\xbf\xb5\xbf\xf5\xbc\xad\xb1\xe24-\xc8\xaf\xbf\xb5\xc0\xc7\xb0\xa1\xb8\xe9\r\nMClass:Clet\r\nSLvl:0000000000000000000001C7E33D2FBC\r\n");

        assert_eq!(app_info.name, "영웅서기4-환영의가면");
        assert_eq!(app_info.aid, "aid");
        assert_eq!(app_info.pid, "pid");
        assert_eq!(app_info.mclass, "Clet");
        assert_eq!(app_info.slvl.as_deref(), Some("0000000000000000000001C7E33D2FBC"));
    }
}
