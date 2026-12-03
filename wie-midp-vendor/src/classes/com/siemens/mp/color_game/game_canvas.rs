use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// abstract class com.siemens.mp.color_game.GameCanvas
#[java_class(
    name = "com/siemens/mp/color_game/GameCanvas",
    extends = "javax/microedition/lcdui/game/GameCanvas",
    public,
    abstract
)]
pub struct GameCanvas;

#[java_methods]
impl GameCanvas {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, suppress_key_events: bool) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.GameCanvas::<init>({this:?}, {suppress_key_events})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/game/GameCanvas",
            "<init>",
            "(Z)V",
            (suppress_key_events,),
        )
        .await
    }
}
