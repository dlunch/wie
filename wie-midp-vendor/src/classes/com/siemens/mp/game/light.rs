use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.siemens.mp.game.Light
#[java_class(name = "com/siemens/mp/game/Light", public)]
pub struct Light;

#[java_methods]
impl Light {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.Light::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, static)]
    async fn set_light_on(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::warn!("stub com.siemens.mp.game.Light::setLightOn()");

        Ok(())
    }

    #[method(public, static)]
    async fn set_light_off(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::warn!("stub com.siemens.mp.game.Light::setLightOff()");

        Ok(())
    }
}
