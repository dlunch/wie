use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.siemens.mp.game.Vibrator
#[java_class(name = "com/siemens/mp/game/Vibrator", public)]
pub struct Vibrator;

#[java_methods]
impl Vibrator {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Vibrator::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, static)]
    async fn trigger_vibrator(_: &Jvm, context: &mut WieJvmContext, duration: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Vibrator::triggerVibrator({duration})");

        context.system().platform().vibrate(duration.max(0) as u64, 100);

        Ok(())
    }

    #[method(public, static)]
    async fn start_vibrator(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::warn!("stub com.siemens.mp.game.Vibrator::startVibrator()");

        Ok(())
    }

    #[method(public, static)]
    async fn stop_vibrator(_: &Jvm, context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Vibrator::stopVibrator()");

        context.system().platform().vibrate(0, 100);

        Ok(())
    }
}
