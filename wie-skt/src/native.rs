mod image;
mod stdlib;
mod svc_ids;
mod wipi_c;

use alloc::{boxed::Box, collections::BTreeMap, format, string::String, sync::Arc, vec::Vec};
use core::pin::Pin;

use jvm::{Jvm, Result as JvmResult};
use wie_backend::{DEFAULT_PHONE_NUMBER, Emulator, Event, NextTick, Options, Platform, System, TaskRunner};
use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation};
use wie_util::Result;
use wie_wipi_java::classes::net::wie::clet::{self, Clet, CletCall, CletCallbacks};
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
    core: ArmCore,
    system: System,
}

#[async_trait::async_trait]
impl CletCallbacks for SktCletContext {
    async fn call(&self, jvm: &Jvm, address: u32, call: CletCall) -> JvmResult<()> {
        let args: &[u32] = match call {
            CletCall::Start => &[0, 0],
            CletCall::Paint => {
                let screen = self.system.platform().screen();
                &[0, 0, screen.width(), screen.height()]
            }
            // Event type 1 is EXIT; key press, release and repeat follow it.
            CletCall::Key { kind, key } => &[(kind + 1) as u32, key as u32, 0],
            CletCall::Notify { kind, param1, param2 } => &[kind as u32, param1 as u32, param2 as u32],
        };
        match self.core.clone().run_function(address, args).await {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = format!("{error}{}", self.core.dump_reg_stack(image::IMAGE_BASE));
                Err(jvm.exception("net/wie/WieError", &message).await)
            }
        }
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
        let clet = image::load(&mut core, &system, archive.image, root)?;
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
    async fn do_start(core: &mut ArmCore, system: &System, root: u32, functions: image::CletFunctions, phone_number: &str) -> Result<()> {
        let protos = [wie_midp::get_protos().into(), wie_wipi_java::get_protos().into()];
        let jvm = JvmSupport::new_jvm(
            system,
            None,
            Box::new(protos),
            &[("wie.phoneNumber", phone_number)],
            RustJavaJvmImplementation,
        )
        .await?;
        let context = Arc::new(SktCletContext {
            core: core.clone(),
            system: system.clone(),
        });
        if let Err(error) = clet::register(&jvm, &RustJavaJvmImplementation, context).await {
            return Err(JvmSupport::to_wie_err(&jvm, error).await);
        }
        wipi_c::register_wipic_svc_handler(core, system, &jvm)?;
        stdlib::register_stdlib_svc_handler(core)?;
        wipi_c::interface::install_wipic_interfaces(core, root)?;
        core.prepare_execution().await?;
        let clet = Clet {
            start_clet: functions.start_clet,
            pause_clet: functions.pause_clet,
            resume_clet: functions.resume_clet,
            destroy_clet: functions.destroy_clet,
            paint_clet: functions.paint_clet,
            handle_clet_event: functions.handle_clet_event,
        };
        if let Err(error) = clet.launch(&jvm).await {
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
