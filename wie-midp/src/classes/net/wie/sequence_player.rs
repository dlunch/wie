use alloc::vec::Vec;

use jvm::{
    Array, ClassInstanceRef, Jvm, Result,
    runtime::{JavaIoInputStream, JavaLangString},
};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{
    io::InputStream,
    lang::{Object, String},
    util::Vector,
};

use wie_backend::{Event, Instant};
use wie_jvm_support::{JvmSupport, WieJvmContext};

use crate::classes::javax::microedition::media::{
    Control, PlayerListener,
    player::{CLOSED, PREFETCHED, REALIZED, STARTED, UNREALIZED},
};

// class net.wie.SequencePlayer
#[java_class(name = "net/wie/SequencePlayer", implements("javax/microedition/media/Player"), public)]
pub struct SequencePlayer {
    #[field(private)]
    audioHandle: i32,
    #[field(private)]
    contentType: ClassInstanceRef<String>,
    #[field(private)]
    duration: i64,
    #[field(private)]
    state: i32,
    #[field(private)]
    loopCount: i32,
    // Passes left in the started or interrupted playback: -1 when unbounded, 0 when none is pending.
    #[field(private)]
    remainingLoops: i32,
    // Identifies the current playback among all players; a pending end of media for another one is dropped.
    #[field(private)]
    generation: i64,
    #[field(private)]
    passStart: i64,
    #[field(private)]
    listeners: ClassInstanceRef<Vector>,
    // Started players stay reachable until their playback ends, is stopped or the player is closed.
    #[field(private, static)]
    startedPlayers: ClassInstanceRef<Vector>,
    #[field(private, static)]
    lastGeneration: i64,
}

#[java_methods]
impl SequencePlayer {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _context: &mut WieJvmContext) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::<clinit>()");

        let started_players = jvm.new_class("java/util/Vector", "()V", ()).await?;
        jvm.put_static_field("net/wie/SequencePlayer", "startedPlayers", "Ljava/util/Vector;", started_players)
            .await
    }

    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        stream: ClassInstanceRef<InputStream>,
        content_type: ClassInstanceRef<String>,
    ) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::<init>({this:?}, {stream:?}, {content_type:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        let data = JavaIoInputStream::read_until_end(jvm, &stream).await?;
        // A null content type is determined from the data signature.
        let content_type_string = if !content_type.is_null() {
            JavaLangString::to_rust_string(jvm, &content_type).await?
        } else if data.starts_with(b"MMMD") {
            "application/vnd.smaf".into()
        } else if data.starts_with(b"MThd") {
            "audio/midi".into()
        } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WAVE") {
            "audio/x-wav".into()
        } else {
            return Err(jvm.exception("javax/microedition/media/MediaException", "Unknown media type").await);
        };
        let audio_handle = match content_type_string.as_str() {
            "application/vnd.smaf" => context.system().audio().load_smaf(&data),
            "audio/midi" | "audio/mid" | "audio/x-midi" | "audio/x-mid" => context.system().audio().load_midi(&data),
            "audio/x-wav" | "audio/wav" => context.system().audio().load_wav(&data),
            _ => return Err(jvm.exception("javax/microedition/media/MediaException", "Unsupported media type").await),
        };
        let Ok(audio_handle) = audio_handle else {
            return Err(jvm.exception("javax/microedition/media/MediaException", "Invalid media data").await);
        };
        let duration = context.system().audio().duration(audio_handle).unwrap();
        let listeners = jvm.new_class("java/util/Vector", "()V", ()).await?;

        jvm.put_field(&this, "net/wie/SequencePlayer", "audioHandle", "I", audio_handle as i32)
            .await?;
        let content_type: ClassInstanceRef<String> = JavaLangString::from_rust_string(jvm, &content_type_string).await?.into();
        jvm.put_field(&this, "net/wie/SequencePlayer", "contentType", "Ljava/lang/String;", content_type)
            .await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "duration", "J", duration as i64).await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "state", "I", UNREALIZED).await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "loopCount", "I", 1).await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "listeners", "Ljava/util/Vector;", listeners)
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn start(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::start({this:?})");

        jvm.invoke_special(&this, "net/wie/SequencePlayer", "begin", "(I)V", (0,)).await
    }

    // Restarts the sequence once or indefinitely regardless of the loop count, for the platform clip APIs.
    #[method(name = "start", public)]
    async fn start_with_repeat(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, repeat: bool) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::start({this:?}, {repeat})");

        let _: () = jvm.invoke_virtual(&this, "net/wie/SequencePlayer", "stop", "()V", ()).await?;
        jvm.invoke_special(&this, "net/wie/SequencePlayer", "begin", "(I)V", (if repeat { -1 } else { 1 },))
            .await
    }

    // `loops` overrides the pending pass count when nonzero.
    #[method(private)]
    async fn begin(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, loops: i32) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::begin({this:?}, {loops})");

        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == CLOSED {
            return Err(jvm.exception("java/lang/IllegalStateException", "Player is closed").await);
        }
        if state == STARTED {
            return Ok(());
        }
        let remaining_loops: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "remainingLoops", "I").await?;
        let remaining_loops = match (loops, remaining_loops) {
            (0, 0) => jvm.get_field(&this, "net/wie/SequencePlayer", "loopCount", "I").await?,
            (0, remaining_loops) => remaining_loops,
            (loops, _) => loops,
        };

        let audio_handle: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "audioHandle", "I").await?;
        let duration = context.system().audio().play(audio_handle as u32, remaining_loops != 1).unwrap();
        let generation: i64 = jvm.get_static_field("net/wie/SequencePlayer", "lastGeneration", "J").await?;
        let generation = generation + 1;
        jvm.put_static_field("net/wie/SequencePlayer", "lastGeneration", "J", generation).await?;
        let now = context.system().platform().now();
        jvm.put_field(&this, "net/wie/SequencePlayer", "generation", "J", generation).await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "remainingLoops", "I", remaining_loops)
            .await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "passStart", "J", now.raw() as i64).await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "state", "I", STARTED).await?;
        let started_players: ClassInstanceRef<Vector> = jvm
            .get_static_field("net/wie/SequencePlayer", "startedPlayers", "Ljava/util/Vector;")
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &started_players,
                "java/util/Vector",
                "addElement",
                "(Ljava/lang/Object;)V",
                (this.clone(),),
            )
            .await?;
        Self::post_event(jvm, &this, "STARTED", Some(0)).await?;
        Self::schedule_end_of_media(jvm, context, generation, now + duration);

        Ok(())
    }

    // Runs on the event loop at the end of a pass of the playback `generation`, if that playback is still current.
    #[method(static)]
    async fn handle_end_of_media(jvm: &Jvm, context: &mut WieJvmContext, generation: i64) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::handleEndOfMedia({generation})");

        let Some(player) = Self::find_started_player(jvm, generation).await? else {
            return Ok(());
        };
        let duration: i64 = jvm.get_field(&player, "net/wie/SequencePlayer", "duration", "J").await?;
        let remaining_loops: i32 = jvm.get_field(&player, "net/wie/SequencePlayer", "remainingLoops", "I").await?;
        if remaining_loops == 1 {
            let audio_handle: i32 = jvm.get_field(&player, "net/wie/SequencePlayer", "audioHandle", "I").await?;
            context.system().audio().stop(audio_handle as u32);
            Self::release_started_player(jvm, &player).await?;
            jvm.put_field(&player, "net/wie/SequencePlayer", "remainingLoops", "I", 0).await?;
            jvm.put_field(&player, "net/wie/SequencePlayer", "state", "I", PREFETCHED).await?;
            return Self::post_event(jvm, &player, "END_OF_MEDIA", Some(duration * 1000)).await;
        }

        if remaining_loops > 1 {
            jvm.put_field(&player, "net/wie/SequencePlayer", "remainingLoops", "I", remaining_loops - 1)
                .await?;
        }
        let pass_start: i64 = jvm.get_field(&player, "net/wie/SequencePlayer", "passStart", "J").await?;
        let pass_start = pass_start + duration;
        jvm.put_field(&player, "net/wie/SequencePlayer", "passStart", "J", pass_start).await?;
        Self::post_event(jvm, &player, "END_OF_MEDIA", Some(duration * 1000)).await?;
        // A listener may have stopped or restarted the player.
        if Self::find_started_player(jvm, generation).await?.is_none() {
            return Ok(());
        }
        Self::post_event(jvm, &player, "STARTED", Some(0)).await?;
        Self::schedule_end_of_media(jvm, context, generation, Instant::from_epoch_millis((pass_start + duration) as u64));

        Ok(())
    }

    #[method(public)]
    async fn stop(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::stop({this:?})");

        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == CLOSED {
            return Err(jvm.exception("java/lang/IllegalStateException", "Player is closed").await);
        }
        if state != STARTED {
            return Ok(());
        }

        let audio_handle: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "audioHandle", "I").await?;
        context.system().audio().stop(audio_handle as u32);
        Self::release_started_player(jvm, &this).await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "state", "I", PREFETCHED).await?;

        let pass_start: i64 = jvm.get_field(&this, "net/wie/SequencePlayer", "passStart", "J").await?;
        let duration: i64 = jvm.get_field(&this, "net/wie/SequencePlayer", "duration", "J").await?;
        let elapsed = (context.system().platform().now().raw() as i64 - pass_start).min(duration);
        Self::post_event(jvm, &this, "STOPPED", Some(elapsed * 1000)).await
    }

    #[method(public)]
    async fn close(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::close({this:?})");

        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == CLOSED {
            return Ok(());
        }

        let audio_handle: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "audioHandle", "I").await?;
        context.system().audio().close(audio_handle as u32).unwrap();
        Self::release_started_player(jvm, &this).await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "state", "I", CLOSED).await?;

        Self::post_event(jvm, &this, "CLOSED", None).await
    }

    #[method(public)]
    async fn realize(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::realize({this:?})");

        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == CLOSED {
            return Err(jvm.exception("java/lang/IllegalStateException", "Player is closed").await);
        }
        if state == UNREALIZED {
            jvm.put_field(&this, "net/wie/SequencePlayer", "state", "I", REALIZED).await?;
        }

        Ok(())
    }

    #[method(public)]
    async fn prefetch(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::prefetch({this:?})");

        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == CLOSED {
            return Err(jvm.exception("java/lang/IllegalStateException", "Player is closed").await);
        }
        if state == UNREALIZED || state == REALIZED {
            jvm.put_field(&this, "net/wie/SequencePlayer", "state", "I", PREFETCHED).await?;
        }

        Ok(())
    }

    #[method(public)]
    async fn deallocate(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::deallocate({this:?})");

        let _: () = jvm.invoke_virtual(&this, "net/wie/SequencePlayer", "stop", "()V", ()).await?;
        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == PREFETCHED {
            jvm.put_field(&this, "net/wie/SequencePlayer", "state", "I", REALIZED).await?;
        }

        Ok(())
    }

    #[method(public)]
    async fn get_state(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i32> {
        tracing::debug!("net.wie.SequencePlayer::getState({this:?})");

        jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await
    }

    #[method(public)]
    async fn get_duration(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i64> {
        tracing::debug!("net.wie.SequencePlayer::getDuration({this:?})");

        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == CLOSED {
            return Err(jvm.exception("java/lang/IllegalStateException", "Player is closed").await);
        }
        let duration: i64 = jvm.get_field(&this, "net/wie/SequencePlayer", "duration", "J").await?;

        Ok(duration * 1000)
    }

    #[method(public)]
    async fn set_loop_count(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, count: i32) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::setLoopCount({this:?}, {count})");

        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == STARTED || state == CLOSED {
            return Err(jvm.exception("java/lang/IllegalStateException", "Player is started or closed").await);
        }
        if count == 0 || count < -1 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid loop count").await);
        }
        jvm.put_field(&this, "net/wie/SequencePlayer", "loopCount", "I", count).await?;
        jvm.put_field(&this, "net/wie/SequencePlayer", "remainingLoops", "I", 0).await
    }

    #[method(public)]
    async fn add_player_listener(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<PlayerListener>,
    ) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::addPlayerListener({this:?}, {listener:?})");

        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == CLOSED {
            return Err(jvm.exception("java/lang/IllegalStateException", "Player is closed").await);
        }
        if listener.is_null() {
            return Ok(());
        }
        let listeners: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/SequencePlayer", "listeners", "Ljava/util/Vector;").await?;
        jvm.invoke_virtual(&listeners, "java/util/Vector", "addElement", "(Ljava/lang/Object;)V", (listener,))
            .await
    }

    #[method(public)]
    async fn remove_player_listener(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<PlayerListener>,
    ) -> Result<()> {
        tracing::debug!("net.wie.SequencePlayer::removePlayerListener({this:?}, {listener:?})");

        let state: i32 = jvm.get_field(&this, "net/wie/SequencePlayer", "state", "I").await?;
        if state == CLOSED {
            return Err(jvm.exception("java/lang/IllegalStateException", "Player is closed").await);
        }
        let listeners: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/SequencePlayer", "listeners", "Ljava/util/Vector;").await?;
        let _: bool = jvm
            .invoke_virtual(&listeners, "java/util/Vector", "removeElement", "(Ljava/lang/Object;)Z", (listener,))
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn set_media_time(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, now: i64) -> Result<i64> {
        tracing::warn!("stub net.wie.SequencePlayer::setMediaTime({this:?}, {now})");

        Err(jvm.exception("javax/microedition/media/MediaException", "Seeking is not supported").await)
    }

    #[method(public)]
    async fn get_media_time(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i64> {
        tracing::warn!("stub net.wie.SequencePlayer::getMediaTime({this:?})");

        Ok(-1)
    }

    #[method(public)]
    async fn get_content_type(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>> {
        tracing::debug!("net.wie.SequencePlayer::getContentType({this:?})");

        jvm.get_field(&this, "net/wie/SequencePlayer", "contentType", "Ljava/lang/String;").await
    }

    #[method(public)]
    async fn get_control(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        control_type: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Control>> {
        tracing::warn!("stub net.wie.SequencePlayer::getControl({this:?}, {control_type:?})");

        if control_type.is_null() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Control type is null").await);
        }

        Ok(None.into())
    }

    #[method(public)]
    async fn get_controls(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<Array<Control>>> {
        tracing::warn!("stub net.wie.SequencePlayer::getControls({this:?})");

        Ok(jvm.instantiate_array("Ljavax/microedition/media/Control;", 0).await?.into())
    }

    // The timer holds only the generation, so a pending end of media keeps no player alive.
    fn schedule_end_of_media(jvm: &Jvm, context: &WieJvmContext, generation: i64, due: Instant) {
        let timer_jvm = jvm.clone();
        context.system().event_queue().push(Event::timer(due, move || {
            let jvm = timer_jvm;
            async move {
                let result: Result<()> = jvm
                    .invoke_static("net/wie/SequencePlayer", "handleEndOfMedia", "(J)V", (generation,))
                    .await;
                match result {
                    Ok(()) => Ok(()),
                    Err(error) => Err(JvmSupport::to_wie_err(&jvm, error).await),
                }
            }
        }));
    }

    async fn find_started_player(jvm: &Jvm, generation: i64) -> Result<Option<ClassInstanceRef<Self>>> {
        let started_players: ClassInstanceRef<Vector> = jvm
            .get_static_field("net/wie/SequencePlayer", "startedPlayers", "Ljava/util/Vector;")
            .await?;
        let count: i32 = jvm.invoke_virtual(&started_players, "java/util/Vector", "size", "()I", ()).await?;
        for index in 0..count {
            let player: ClassInstanceRef<Self> = jvm
                .invoke_virtual(&started_players, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (index,))
                .await?;
            if jvm.get_field::<i64>(&player, "net/wie/SequencePlayer", "generation", "J").await? == generation {
                return Ok(Some(player));
            }
        }

        Ok(None)
    }

    async fn release_started_player(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> Result<()> {
        let started_players: ClassInstanceRef<Vector> = jvm
            .get_static_field("net/wie/SequencePlayer", "startedPlayers", "Ljava/util/Vector;")
            .await?;
        let _: bool = jvm
            .invoke_virtual(
                &started_players,
                "java/util/Vector",
                "removeElement",
                "(Ljava/lang/Object;)Z",
                (this.clone(),),
            )
            .await?;

        Ok(())
    }

    // Calls every registered listener on the current thread, in the order the player's actions occur.
    async fn post_event(jvm: &Jvm, this: &ClassInstanceRef<Self>, event: &str, media_time: Option<i64>) -> Result<()> {
        let event: ClassInstanceRef<String> = jvm
            .get_static_field("javax/microedition/media/PlayerListener", event, "Ljava/lang/String;")
            .await?;
        let event_data: ClassInstanceRef<Object> = match media_time {
            Some(media_time) => jvm.new_class("java/lang/Long", "(J)V", (media_time,)).await?.into(),
            None => None.into(),
        };
        let listeners: ClassInstanceRef<Vector> = jvm.get_field(this, "net/wie/SequencePlayer", "listeners", "Ljava/util/Vector;").await?;
        let count: i32 = jvm.invoke_virtual(&listeners, "java/util/Vector", "size", "()I", ()).await?;
        // A listener may add or remove listeners while being notified.
        let snapshot = jvm.instantiate_array("Ljava/lang/Object;", count as usize).await?;
        let _: () = jvm
            .invoke_virtual(&listeners, "java/util/Vector", "copyInto", "([Ljava/lang/Object;)V", (snapshot.clone(),))
            .await?;
        let snapshot: Vec<ClassInstanceRef<PlayerListener>> = jvm.load_array(&snapshot, 0, count as usize).await?;
        for listener in snapshot {
            let _: () = jvm
                .invoke_virtual(
                    &listener,
                    "javax/microedition/media/PlayerListener",
                    "playerUpdate",
                    "(Ljavax/microedition/media/Player;Ljava/lang/String;Ljava/lang/Object;)V",
                    (this.clone(), event.clone(), event_data.clone()),
                )
                .await?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    extern crate std;

    use alloc::{boxed::Box, format, string::String as RustString, sync::Arc, vec, vec::Vec};
    use std::sync::Mutex;

    use jvm::{Array, ClassInstanceRef, JavaError, Jvm, Result as JvmResult, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};
    use rustjava_runtime::classes::java::{
        lang::{Object, String},
        util::Vector,
    };
    use test_utils::{TestClock, TestPlatform, run_jvm_test_with_system};
    use wie_backend::{AudioCommand, Event, System};
    use wie_jvm_support::WieJvmContext;

    use crate::{
        classes::{javax::microedition::media::Player, net::wie::EventQueue},
        get_protos,
    };

    #[java_class(name = "test/RecordingListener", implements("javax/microedition/media/PlayerListener"), public)]
    struct RecordingListener {
        #[field(public)]
        events: ClassInstanceRef<Vector>,
    }

    #[java_methods]
    impl RecordingListener {
        #[method(constructor, public)]
        async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
            let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
            let events = jvm.new_class("java/util/Vector", "()V", ()).await?;
            jvm.put_field(&this, "test/RecordingListener", "events", "Ljava/util/Vector;", events)
                .await
        }

        #[method(public)]
        async fn player_update(
            jvm: &Jvm,
            _: &mut WieJvmContext,
            this: ClassInstanceRef<Self>,
            _player: ClassInstanceRef<Player>,
            event: ClassInstanceRef<String>,
            event_data: ClassInstanceRef<Object>,
        ) -> JvmResult<()> {
            let mut event = JavaLangString::to_rust_string(jvm, &event).await?;
            if !event_data.is_null() {
                let media_time: i64 = jvm.invoke_virtual(&event_data, "java/lang/Long", "longValue", "()J", ()).await?;
                event = format!("{event}@{media_time}");
            }
            let events: ClassInstanceRef<Vector> = jvm.get_field(&this, "test/RecordingListener", "events", "Ljava/util/Vector;").await?;
            let event = JavaLangString::from_rust_string(jvm, &event).await?;
            jvm.invoke_virtual(&events, "java/util/Vector", "addElement", "(Ljava/lang/Object;)V", (event,))
                .await
        }
    }

    async fn take_events(jvm: &Jvm, listener: &ClassInstanceRef<RecordingListener>) -> JvmResult<Vec<RustString>> {
        let events: ClassInstanceRef<Vector> = jvm.get_field(listener, "test/RecordingListener", "events", "Ljava/util/Vector;").await?;
        let count: i32 = jvm.invoke_virtual(&events, "java/util/Vector", "size", "()I", ()).await?;
        let mut result = Vec::new();
        for index in 0..count {
            let event: ClassInstanceRef<String> = jvm
                .invoke_virtual(&events, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (index,))
                .await?;
            result.push(JavaLangString::to_rust_string(jvm, &event).await?);
        }
        let _: () = jvm.invoke_virtual(&events, "java/util/Vector", "removeAllElements", "()V", ()).await?;
        Ok(result)
    }

    // Runs the event loop once at `now`, which fires the end-of-media timers that are due.
    async fn advance(jvm: &Jvm, system: &System, clock: &TestClock, now: u64) -> JvmResult<()> {
        clock.set(now);
        system.event_queue().push(Event::Redraw);
        let queue: ClassInstanceRef<EventQueue> = jvm
            .invoke_static("net/wie/EventQueue", "getEventQueue", "()Lnet/wie/EventQueue;", ())
            .await?;
        let event: ClassInstanceRef<Array<i32>> = jvm.instantiate_array("I", 4).await?.into();
        jvm.invoke_virtual(&queue, "net/wie/EventQueue", "getNextEvent", "([I)V", (event,)).await
    }

    // A mobile-standard SMAF track with one note ending after 100 ms.
    async fn create_player(jvm: &Jvm) -> JvmResult<ClassInstanceRef<Player>> {
        let mut track = vec![2, 0, 0, 0];
        track.extend_from_slice(&[0; 16]);
        track.extend_from_slice(b"Mtsq\0\0\0\x09\0\x90\x3c\x40\x64\x64\xff\x2f\0");
        let mut smaf = b"MMMD".to_vec();
        smaf.extend_from_slice(&(track.len() as u32 + 10).to_be_bytes());
        smaf.extend_from_slice(b"MTR\0");
        smaf.extend_from_slice(&(track.len() as u32).to_be_bytes());
        smaf.extend(track);
        smaf.extend_from_slice(&[0, 0]);
        let data = jvm.instantiate_array("B", smaf.len()).await?;
        jvm.store_array(&data, 0, smaf.into_iter().map(|byte| byte as i8)).await?;
        let stream = jvm.new_class("java/io/ByteArrayInputStream", "([B)V", (data,)).await?;
        let content_type = JavaLangString::from_rust_string(jvm, "application/vnd.smaf").await?;
        jvm.invoke_static(
            "javax/microedition/media/Manager",
            "createPlayer",
            "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/microedition/media/Player;",
            (stream, content_type),
        )
        .await
    }

    #[test]
    fn sequence_player_follows_states_loop_count_and_listener_events() {
        let clock = TestClock::new();
        let commands = Arc::new(Mutex::new(Vec::new()));
        let recorded = commands.clone();
        let platform = TestPlatform::with_clock(clock.clone()).with_audio_handler(move |command| recorded.lock().unwrap().push(command));
        let result = run_jvm_test_with_system(
            Box::new([get_protos().into(), Box::new([RecordingListener::as_proto()])]),
            Box::new(platform),
            move |jvm, system| async move {
                let player = create_player(&jvm).await?;
                let class = "javax/microedition/media/Player";
                let listener: ClassInstanceRef<RecordingListener> = jvm.new_class("test/RecordingListener", "()V", ()).await?.into();
                let _: () = jvm
                    .invoke_virtual(
                        &player,
                        class,
                        "addPlayerListener",
                        "(Ljavax/microedition/media/PlayerListener;)V",
                        (listener.clone(),),
                    )
                    .await?;
                assert_eq!(jvm.invoke_virtual::<_, i32>(&player, class, "getState", "()I", ()).await?, 100);
                assert_eq!(jvm.invoke_virtual::<_, i64>(&player, class, "getDuration", "()J", ()).await?, 100_000);

                // Two passes: the sink repeats and the player stops it after the second end of media.
                let _: () = jvm.invoke_virtual(&player, class, "setLoopCount", "(I)V", (2,)).await?;
                let _: () = jvm.invoke_virtual(&player, class, "start", "()V", ()).await?;
                assert_eq!(jvm.invoke_virtual::<_, i32>(&player, class, "getState", "()I", ()).await?, 400);
                assert!(matches!(commands.lock().unwrap().last(), Some(AudioCommand::Play { repeat: true, .. })));
                let started: JvmResult<()> = jvm.invoke_virtual(&player, class, "setLoopCount", "(I)V", (1,)).await;
                let Err(JavaError::JavaException(exception)) = started else {
                    panic!("changed the loop count while started")
                };
                assert!(jvm.is_instance(&*exception, "java/lang/IllegalStateException"));
                advance(&jvm, &system, &clock, 99).await?;
                assert_eq!(take_events(&jvm, &listener).await?, ["started@0"]);
                advance(&jvm, &system, &clock, 100).await?;
                assert_eq!(take_events(&jvm, &listener).await?, ["endOfMedia@100000", "started@0"]);
                assert_eq!(jvm.invoke_virtual::<_, i32>(&player, class, "getState", "()I", ()).await?, 400);
                advance(&jvm, &system, &clock, 200).await?;
                assert_eq!(take_events(&jvm, &listener).await?, ["endOfMedia@100000"]);
                assert_eq!(jvm.invoke_virtual::<_, i32>(&player, class, "getState", "()I", ()).await?, 300);
                assert!(matches!(commands.lock().unwrap().last(), Some(AudioCommand::Stop { .. })));

                // A stop retires the pending end of media, and a restart resumes the remaining pass.
                let _: () = jvm.invoke_virtual(&player, class, "start", "()V", ()).await?;
                advance(&jvm, &system, &clock, 250).await?;
                let _: () = jvm.invoke_virtual(&player, class, "stop", "()V", ()).await?;
                advance(&jvm, &system, &clock, 400).await?;
                assert_eq!(take_events(&jvm, &listener).await?, ["started@0", "stopped@50000"]);
                let _: () = jvm.invoke_virtual(&player, class, "start", "()V", ()).await?;
                advance(&jvm, &system, &clock, 500).await?;
                assert_eq!(take_events(&jvm, &listener).await?, ["started@0", "endOfMedia@100000", "started@0"]);
                advance(&jvm, &system, &clock, 600).await?;
                assert_eq!(take_events(&jvm, &listener).await?, ["endOfMedia@100000"]);

                let _: () = jvm.invoke_virtual(&player, class, "close", "()V", ()).await?;
                assert_eq!(take_events(&jvm, &listener).await?, ["closed"]);
                assert_eq!(jvm.invoke_virtual::<_, i32>(&player, class, "getState", "()I", ()).await?, 0);
                let closed: JvmResult<()> = jvm.invoke_virtual(&player, class, "start", "()V", ()).await;
                let Err(JavaError::JavaException(exception)) = closed else {
                    panic!("started a closed player")
                };
                assert!(jvm.is_instance(&*exception, "java/lang/IllegalStateException"));
                Ok(())
            },
        );
        result.unwrap();
    }

    #[test]
    fn started_players_stay_reachable_until_their_playback_ends_or_they_close() {
        let clock = TestClock::new();
        let result = run_jvm_test_with_system(
            Box::new([get_protos().into()]),
            Box::new(TestPlatform::with_clock(clock.clone())),
            move |jvm, system| async move {
                let class = "javax/microedition/media/Player";
                let frame = jvm.push_native_frame(&[]);
                let single = create_player(&jvm).await?;
                let looping = create_player(&jvm).await?;
                let _: () = jvm.invoke_virtual(&looping, class, "setLoopCount", "(I)V", (-1,)).await?;
                let _: () = jvm.invoke_virtual(&single, class, "start", "()V", ()).await?;
                let _: () = jvm.invoke_virtual(&looping, class, "start", "()V", ()).await?;
                let single_root = jvm.new_global_ref(&single).unwrap();
                let looping_root = jvm.new_global_ref(&looping).unwrap();
                drop(frame);
                jvm.collect_garbage().unwrap();
                drop((single_root, looping_root));
                assert_eq!(jvm.collect_garbage().unwrap(), 0, "started players the app dropped must stay reachable");

                let single_root = jvm.new_global_ref(&single).unwrap();
                let looping_root = jvm.new_global_ref(&looping).unwrap();
                let frame = jvm.push_native_frame(&[]);
                advance(&jvm, &system, &clock, 100).await?;
                drop(frame);
                jvm.collect_garbage().unwrap();
                drop(single_root);
                assert!(jvm.collect_garbage().unwrap() > 0, "a finished player must be released");
                drop(looping_root);
                assert_eq!(jvm.collect_garbage().unwrap(), 0, "a looping player must stay reachable");

                let looping_root = jvm.new_global_ref(&looping).unwrap();
                let frame = jvm.push_native_frame(&[]);
                let _: () = jvm.invoke_virtual(&looping_root, class, "close", "()V", ()).await?;
                drop(frame);
                jvm.collect_garbage().unwrap();
                drop(looping_root);
                assert!(
                    jvm.collect_garbage().unwrap() > 0,
                    "a closed player must be released while its end of media is pending"
                );
                advance(&jvm, &system, &clock, 300).await
            },
        );
        result.unwrap();
    }
}
