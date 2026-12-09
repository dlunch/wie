use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::{Object, String};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::media::{
    Player,
    player::{CLOSED, PREFETCHED},
};

use crate::classes::org::kwis::msp::media::{Clip, play_listener::END_OF_DATA};

// Reports the end of a clip's playback, after its last pass, to the clip's listener.
// class net.wie.ClipPlayerListener
#[java_class(name = "net/wie/ClipPlayerListener", implements("javax/microedition/media/PlayerListener"), public)]
pub struct ClipPlayerListener {
    #[field(private)]
    clip: ClassInstanceRef<Clip>,
}

#[java_methods]
impl ClipPlayerListener {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, clip: ClassInstanceRef<Clip>) -> JvmResult<()> {
        tracing::debug!("net.wie.ClipPlayerListener::<init>({this:?}, {clip:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "net/wie/ClipPlayerListener", "clip", "Lorg/kwis/msp/media/Clip;", clip)
            .await
    }

    #[method(public)]
    async fn player_update(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        player: ClassInstanceRef<Player>,
        event: ClassInstanceRef<String>,
        event_data: ClassInstanceRef<Object>,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.ClipPlayerListener::playerUpdate({this:?}, {player:?}, {event:?}, {event_data:?})");

        let clip: ClassInstanceRef<Clip> = jvm
            .get_field(&this, "net/wie/ClipPlayerListener", "clip", "Lorg/kwis/msp/media/Clip;")
            .await?;
        let state: i32 = jvm
            .invoke_virtual(&player, "javax/microedition/media/Player", "getState", "()I", ())
            .await?;
        // Replacing the clip data closes its player, which ends playback without an event.
        if state == CLOSED {
            jvm.put_field(&clip, "org/kwis/msp/media/Clip", "playing", "Z", false).await?;
            return jvm.put_field(&clip, "org/kwis/msp/media/Clip", "paused", "Z", false).await;
        }

        let end_of_media: ClassInstanceRef<String> = jvm
            .get_static_field("javax/microedition/media/PlayerListener", "END_OF_MEDIA", "Ljava/lang/String;")
            .await?;
        if !jvm
            .invoke_virtual::<_, bool>(&event, "java/lang/String", "equals", "(Ljava/lang/Object;)Z", (end_of_media,))
            .await?
            || state != PREFETCHED
        {
            return Ok(());
        }

        jvm.put_field(&clip, "org/kwis/msp/media/Clip", "playing", "Z", false).await?;
        let _: bool = jvm
            .invoke_virtual(&clip, "org/kwis/msp/media/Clip", "playUpdate", "(II)Z", (END_OF_DATA, 0))
            .await?;

        Ok(())
    }
}
