mod daf;
mod stdlib;
mod svc_ids;
mod wipi_c;

use alloc::{boxed::Box, collections::BTreeMap, format, string::String, sync::Arc, vec, vec::Vec};
use core::pin::Pin;

use jvm::{Jvm, Result as JvmResult, runtime::JavaLangString};
use wie_backend::{DEFAULT_PHONE_NUMBER, Emulator, Event, NextTick, Options, Platform, System, TaskRunner};
use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::{JvmImplementation, JvmSupport, RustJavaJvmImplementation};
use wie_util::Result;
use wie_wipi_java::{
    CletContext,
    classes::net::wie::{CletWrapper, CletWrapperCard},
};
use wipi_types::skt::wipic::ApiLinkTable;

use crate::SktNativeArchive;

const SVC_CATEGORY_WIPIC: u32 = 1;
const SVC_CATEGORY_STDLIB: u32 = 2;

struct SktTaskRunner {
    core: ArmCore,
}

#[async_trait::async_trait]
impl TaskRunner for SktTaskRunner {
    async fn run(&self, future: Pin<Box<dyn Future<Output = Result<()>> + Send>>) -> Result<()> {
        self.core.run_in_thread(move || future)?.await
    }
}

struct SktCletContext {
    functions: daf::CletFunctions,
    core: ArmCore,
    system: System,
}

impl SktCletContext {
    async fn run_function(&self, jvm: &Jvm, address: u32, args: &[u32]) -> JvmResult<()> {
        let result = self.core.clone().run_function(address, args).await;
        match result {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = format!("{error}{}", self.core.dump_reg_stack(daf::CODE_BASE));
                Err(jvm.exception("net/wie/WieError", &message).await)
            }
        }
    }
}

#[async_trait::async_trait]
impl CletContext for SktCletContext {
    async fn start(&self, jvm: &Jvm) -> JvmResult<()> {
        self.run_function(jvm, self.functions.start_clet, &[0, 0]).await
    }

    async fn pause(&self, jvm: &Jvm) -> JvmResult<()> {
        self.run_function(jvm, self.functions.pause_clet, &[]).await
    }

    async fn resume(&self, jvm: &Jvm) -> JvmResult<()> {
        self.run_function(jvm, self.functions.resume_clet, &[]).await
    }

    async fn destroy(&self, jvm: &Jvm) -> JvmResult<()> {
        self.run_function(jvm, self.functions.destroy_clet, &[]).await
    }

    async fn paint(&self, jvm: &Jvm) -> JvmResult<()> {
        let screen = self.system.platform().screen();
        self.run_function(jvm, self.functions.paint_clet, &[0, 0, screen.width(), screen.height()])
            .await
    }

    async fn key_notify(&self, jvm: &Jvm, kind: i32, key: i32) -> JvmResult<()> {
        // Event type 1 is EXIT; key press, release and repeat follow it.
        self.run_function(jvm, self.functions.handle_clet_event, &[(kind + 1) as u32, key as u32, 0])
            .await
    }

    async fn notify_event(&self, jvm: &Jvm, kind: i32, param1: i32, param2: i32) -> JvmResult<()> {
        self.run_function(jvm, self.functions.handle_clet_event, &[kind as u32, param1 as u32, param2 as u32])
            .await
    }
}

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
        let phone_number = options.phone_number.take().unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into());
        let mut core = ArmCore::new(options)?;
        let system = System::new(platform, archive.pid, archive.pid, SktTaskRunner { core: core.clone() });
        Allocator::init(&mut core)?;
        let root = Allocator::alloc(&mut core, size_of::<ApiLinkTable>() as u32)?;
        let clet = daf::load(&mut core, &system, archive.daf, root)?;
        tracing::info!("Loading SKT WIPI-C application {}, startClet={:#x}", archive.pid, clet.start_clet);
        for (name, data) in files.into_iter().chain(additional_archives.into_iter().flatten()) {
            system.filesystem().add_virtual(&name, data);
        }

        let mut core_clone = core.clone();
        let system_clone = system.clone();
        system.spawn(async move || Self::do_start(&mut core_clone, &system_clone, root, clet, &phone_number).await);
        Ok(Self { core, system })
    }

    #[tracing::instrument(name = "start", skip_all)]
    async fn do_start(core: &mut ArmCore, system: &System, root: u32, functions: daf::CletFunctions, phone_number: &str) -> Result<()> {
        let protos = [wie_midp::get_protos().into(), wie_wipi_java::get_protos().into()];
        let jvm = JvmSupport::new_jvm(
            system,
            None,
            Box::new(protos),
            &[("wie.phoneNumber", phone_number)],
            RustJavaJvmImplementation,
        )
        .await?;
        let context: Arc<dyn CletContext> = Arc::new(SktCletContext {
            functions,
            core: core.clone(),
            system: system.clone(),
        });
        if let Err(error) = async {
            for proto in [CletWrapper::as_proto(), CletWrapperCard::as_proto()] {
                let class = RustJavaJvmImplementation.define_class_rust(&jvm, proto, context.clone()).await?;
                jvm.register_class(class, None).await?;
            }
            Ok(())
        }
        .await
        {
            return Err(JvmSupport::to_wie_err(&jvm, error).await);
        }
        wipi_c::register_wipic_svc_handler(core, system, &jvm)?;
        stdlib::register_stdlib_svc_handler(core, system)?;
        wipi_c::interface::install_wipic_interfaces(core, root)?;
        core.prepare_execution().await?;
        if let Err(error) = async {
            let main_class = JavaLangString::from_rust_string(&jvm, "net/wie/CletWrapper").await?;
            let args = jvm.instantiate_array("Ljava/lang/String;", 1).await?;
            jvm.store_array(&args, 0, vec![main_class]).await?;
            jvm.invoke_static::<_, ()>("org/kwis/msp/lcdui/Main", "startClet", "([Ljava/lang/String;)V", (args,))
                .await
        }
        .await
        {
            return Err(JvmSupport::to_wie_err(&jvm, error).await);
        }
        jvm.detach_thread().unwrap();
        Ok(())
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
