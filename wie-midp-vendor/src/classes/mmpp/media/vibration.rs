use jvm::{Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

const LEVELS: i32 = 10;

// class mmpp.media.Vibration
#[java_class(name = "mmpp/media/Vibration", public, final)]
pub struct Vibration;

#[java_methods]
impl Vibration {
    #[method(public, static)]
    async fn get_level_num(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::debug!("mmpp.media.Vibration::getLevelNum()");

        Ok(LEVELS)
    }

    #[method(public, static)]
    async fn start(_: &Jvm, context: &mut WieJvmContext, level: i32, timeout: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.media.Vibration::start({level}, {timeout})");

        let intensity = (level.clamp(0, LEVELS) * 100 / LEVELS) as u8;
        context.system().platform().vibrate(timeout.max(0) as u64, intensity);

        Ok(())
    }

    #[method(public, static)]
    async fn stop(_: &Jvm, context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("mmpp.media.Vibration::stop()");

        context.system().platform().vibrate(0, 0);

        Ok(())
    }
}
