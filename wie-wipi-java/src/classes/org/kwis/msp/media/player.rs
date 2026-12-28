use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::media::Player as MidpPlayer;

use crate::classes::org::kwis::msp::media::{
    BaseClip, Clip,
    play_listener::{PAUSE, RESUME, START, STOP},
};

// class org.kwis.msp.media.Player
#[java_class(name = "org/kwis/msp/media/Player", public)]
pub struct Player;

#[java_methods]
impl Player {
    #[method(public, static)]
    async fn pause(jvm: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::pause({clip:?})");

        if clip.is_null() || !jvm.is_instance(&**clip, "org/kwis/msp/media/Clip") {
            tracing::warn!("stub org.kwis.msp.media.Player::pause({clip:?}): not a Clip");
            return Ok(false);
        }

        jvm.invoke_static("org/kwis/msp/media/Player", "pause", "(Lorg/kwis/msp/media/Clip;)Z", (clip,))
            .await
    }

    #[method(public, static)]
    async fn stop(jvm: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::stop({clip:?})");

        if clip.is_null() || !jvm.is_instance(&**clip, "org/kwis/msp/media/Clip") {
            tracing::warn!("stub org.kwis.msp.media.Player::stop({clip:?}): not a Clip");
            return Ok(false);
        }

        jvm.invoke_static("org/kwis/msp/media/Player", "stop", "(Lorg/kwis/msp/media/Clip;)Z", (clip,))
            .await
    }

    #[method(public, static)]
    async fn resume(jvm: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::resume({clip:?})");

        if clip.is_null() || !jvm.is_instance(&**clip, "org/kwis/msp/media/Clip") {
            tracing::warn!("stub org.kwis.msp.media.Player::resume({clip:?}): not a Clip");
            return Ok(false);
        }

        jvm.invoke_static("org/kwis/msp/media/Player", "resume", "(Lorg/kwis/msp/media/Clip;)Z", (clip,))
            .await
    }

    #[method(public, static)]
    async fn play(jvm: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>, repeat: bool) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::play({clip:?}, {repeat})");

        if clip.is_null() || !jvm.is_instance(&**clip, "org/kwis/msp/media/Clip") {
            tracing::warn!("stub org.kwis.msp.media.Player::play({clip:?}, {repeat}): not a Clip");
            return Ok(false);
        }

        jvm.invoke_static("org/kwis/msp/media/Player", "play", "(Lorg/kwis/msp/media/Clip;Z)Z", (clip, repeat))
            .await
    }

    #[method(public, static)]
    async fn record(_: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>) -> JvmResult<bool> {
        tracing::warn!("stub org.kwis.msp.media.Player::record({clip:?})");

        Ok(false)
    }

    #[method(name = "record", public, static)]
    async fn record_clip(_: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<Clip>) -> JvmResult<bool> {
        tracing::warn!("stub org.kwis.msp.media.Player::record({clip:?})");

        Ok(false)
    }

    #[method(name = "play", public, static)]
    async fn play_clip(jvm: &Jvm, _context: &mut WieJvmContext, clip: ClassInstanceRef<Clip>, repeat: bool) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::play({clip:?}, {repeat})");

        if clip.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "clip is null").await);
        }

        let player: ClassInstanceRef<MidpPlayer> = jvm
            .invoke_virtual(
                &clip,
                "org/kwis/msp/media/Clip",
                "getOrCreatePlayer",
                "()Ljavax/microedition/media/Player;",
                (),
            )
            .await?;
        if player.is_null() {
            return Ok(false);
        }
        let _: () = jvm.invoke_virtual(&player, "net/wie/SequencePlayer", "start", "(Z)V", (repeat,)).await?;
        jvm.put_field(&clip, "org/kwis/msp/media/Clip", "playing", "Z", true).await?;
        jvm.put_field(&clip, "org/kwis/msp/media/Clip", "paused", "Z", false).await?;
        jvm.put_field(&clip, "org/kwis/msp/media/Clip", "repeat", "Z", repeat).await?;
        let _: bool = jvm
            .invoke_virtual(&clip, "org/kwis/msp/media/Clip", "playUpdate", "(II)Z", (START, 0))
            .await?;

        Ok(true)
    }

    #[method(name = "stop", public, static)]
    async fn stop_clip(jvm: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<Clip>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::stop({clip:?})");

        if clip.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "clip is null").await);
        }

        let playing: bool = jvm.get_field(&clip, "org/kwis/msp/media/Clip", "playing", "Z").await?;
        if !playing {
            return Ok(false);
        }

        let player: ClassInstanceRef<MidpPlayer> = jvm
            .get_field(&clip, "org/kwis/msp/media/BaseClip", "player", "Ljavax/microedition/media/Player;")
            .await?;
        if !player.is_null() {
            let _: () = jvm.invoke_virtual(&player, "javax/microedition/media/Player", "stop", "()V", ()).await?;
        }
        jvm.put_field(&clip, "org/kwis/msp/media/Clip", "playing", "Z", false).await?;
        jvm.put_field(&clip, "org/kwis/msp/media/Clip", "paused", "Z", false).await?;
        let _: bool = jvm
            .invoke_virtual(&clip, "org/kwis/msp/media/Clip", "playUpdate", "(II)Z", (STOP, 0))
            .await?;

        Ok(true)
    }

    #[method(name = "pause", public, static)]
    async fn pause_clip(jvm: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<Clip>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::pause({clip:?})");

        if clip.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "clip is null").await);
        }

        let playing: bool = jvm.get_field(&clip, "org/kwis/msp/media/Clip", "playing", "Z").await?;
        let paused: bool = jvm.get_field(&clip, "org/kwis/msp/media/Clip", "paused", "Z").await?;
        if !playing || paused {
            return Ok(false);
        }

        let player: ClassInstanceRef<MidpPlayer> = jvm
            .get_field(&clip, "org/kwis/msp/media/BaseClip", "player", "Ljavax/microedition/media/Player;")
            .await?;
        if !player.is_null() {
            let _: () = jvm.invoke_virtual(&player, "javax/microedition/media/Player", "stop", "()V", ()).await?;
        }
        jvm.put_field(&clip, "org/kwis/msp/media/Clip", "paused", "Z", true).await?;
        let _: bool = jvm
            .invoke_virtual(&clip, "org/kwis/msp/media/Clip", "playUpdate", "(II)Z", (PAUSE, 0))
            .await?;

        Ok(true)
    }

    #[method(name = "resume", public, static)]
    async fn resume_clip(jvm: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<Clip>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::resume({clip:?})");

        if clip.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "clip is null").await);
        }

        let paused: bool = jvm.get_field(&clip, "org/kwis/msp/media/Clip", "paused", "Z").await?;
        if !paused {
            return Ok(false);
        }

        let player: ClassInstanceRef<MidpPlayer> = jvm
            .invoke_virtual(
                &clip,
                "org/kwis/msp/media/Clip",
                "getOrCreatePlayer",
                "()Ljavax/microedition/media/Player;",
                (),
            )
            .await?;
        if player.is_null() {
            return Ok(false);
        }
        let repeat: bool = jvm.get_field(&clip, "org/kwis/msp/media/Clip", "repeat", "Z").await?;
        // The sequence player cannot seek, so a resumed clip restarts from the beginning.
        let _: () = jvm.invoke_virtual(&player, "net/wie/SequencePlayer", "start", "(Z)V", (repeat,)).await?;
        jvm.put_field(&clip, "org/kwis/msp/media/Clip", "paused", "Z", false).await?;
        let _: bool = jvm
            .invoke_virtual(&clip, "org/kwis/msp/media/Clip", "playUpdate", "(II)Z", (RESUME, 0))
            .await?;

        Ok(true)
    }
}

#[cfg(test)]
mod test {
    extern crate std;

    use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
    use std::sync::Mutex;

    use bytemuck::cast_slice;
    use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};
    use rustjava_runtime::classes::java::{
        lang::{Object, String},
        util::Vector,
    };
    use test_utils::{TestClock, TestPlatform, run_jvm_test_with_system};
    use wie_backend::{AudioCommand, AudioEventData, Event, System};
    use wie_jvm_support::WieJvmContext;
    use wie_midp::classes::net::wie::EventQueue;
    use wie_util::Result;

    use crate::{
        classes::org::kwis::msp::media::{
            Clip,
            play_listener::{END_OF_DATA, PAUSE, RESUME, START, STOP},
        },
        get_protos,
    };

    #[test]
    fn test_clip_playback_reuses_player_until_buffer_replacement() -> Result<()> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let recorded = commands.clone();
        let platform = TestPlatform::new().with_audio_handler(move |command| recorded.lock().unwrap().push(command));
        run_jvm_test_with_system(
            Box::new([wie_midp::get_protos().into(), get_protos().into()]),
            Box::new(platform),
            |jvm, _| async move {
                // A single SMAF note with a 20 ms gate time.
                let mut smaf = *b"MMMD\0\0\0\x0dSEQU\0\0\0\x03\0\x21\x01\0\0";
                let r#type: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "audio/test").await?.into();
                let data = jvm.instantiate_array("B", smaf.len()).await?;
                let clip: ClassInstanceRef<Clip> = jvm
                    .new_class("org/kwis/msp/media/Clip", "(Ljava/lang/String;[B)V", (r#type, data.clone()))
                    .await?
                    .into();

                let stopped_before_play: bool = jvm
                    .invoke_static("org/kwis/msp/media/Player", "stop", "(Lorg/kwis/msp/media/Clip;)Z", (clip.clone(),))
                    .await?;
                assert!(!stopped_before_play);

                jvm.store_array(&data, 0, cast_slice::<u8, i8>(&smaf).iter().copied()).await?;
                let played: bool = jvm
                    .invoke_static("org/kwis/msp/media/Player", "play", "(Lorg/kwis/msp/media/Clip;Z)Z", (clip.clone(), true))
                    .await?;
                let stopped: bool = jvm
                    .invoke_static("org/kwis/msp/media/Player", "stop", "(Lorg/kwis/msp/media/Clip;)Z", (clip.clone(),))
                    .await?;

                assert!(played);
                assert!(stopped);

                let replayed: bool = jvm
                    .invoke_static(
                        "org/kwis/msp/media/Player",
                        "play",
                        "(Lorg/kwis/msp/media/Clip;Z)Z",
                        (clip.clone(), false),
                    )
                    .await?;
                assert!(replayed);

                smaf[17] = 0x22;
                jvm.store_array(&data, 0, cast_slice::<u8, i8>(&smaf).iter().copied()).await?;
                let _: () = jvm
                    .invoke_virtual(&clip, "org/kwis/msp/media/Clip", "setBuffer", "([BI)V", (data, smaf.len() as i32))
                    .await?;
                let played_replacement: bool = jvm
                    .invoke_static(
                        "org/kwis/msp/media/Player",
                        "play",
                        "(Lorg/kwis/msp/media/Clip;Z)Z",
                        (clip.clone(), false),
                    )
                    .await?;
                assert!(played_replacement);

                smaf[17] = 0x23;
                let source = jvm.instantiate_array("B", smaf.len() + 2).await?;
                jvm.store_array(&source, 1, cast_slice::<u8, i8>(&smaf).iter().copied()).await?;
                let written: i32 = jvm
                    .invoke_virtual(
                        &clip,
                        "org/kwis/msp/media/Clip",
                        "putData",
                        "([BII)I",
                        (source.clone(), 1, smaf.len() as i32),
                    )
                    .await?;
                assert_eq!(written, smaf.len() as i32);
                jvm.store_array(&source, 18, [0x24i8]).await?;
                let played_copy: bool = jvm
                    .invoke_static(
                        "org/kwis/msp/media/Player",
                        "play",
                        "(Lorg/kwis/msp/media/Clip;Z)Z",
                        (clip.clone(), false),
                    )
                    .await?;
                assert!(played_copy);

                let _: () = jvm.invoke_virtual(&clip, "org/kwis/msp/media/Clip", "clearData", "()V", ()).await?;
                let played_empty: bool = jvm
                    .invoke_static("org/kwis/msp/media/Player", "play", "(Lorg/kwis/msp/media/Clip;Z)Z", (clip, false))
                    .await?;
                assert!(!played_empty);

                Ok(())
            },
        )?;

        let commands = commands.lock().unwrap();
        assert_eq!(commands.len(), 8);
        let AudioCommand::Play { handle: first_handle, .. } = &commands[0] else {
            panic!("expected playback");
        };
        assert!(matches!(&commands[2], AudioCommand::Play { handle, .. } if handle == first_handle));
        assert!(matches!(&commands[4], AudioCommand::Play { handle, .. } if handle != first_handle));
        for (index, note, repeated) in [(0, 61, true), (2, 61, false), (4, 62, false), (6, 63, false)] {
            let AudioCommand::Play {
                handle, sequence, repeat, ..
            } = &commands[index]
            else {
                panic!("expected playback");
            };
            assert_eq!(*repeat, repeated);
            assert!(
                sequence
                    .events
                    .iter()
                    .any(|event| matches!(&event.data, AudioEventData::Midi(data) if data[0] == 0x90 && data[1] == note))
            );
            assert!(matches!(commands[index + 1], AudioCommand::Stop { handle: stopped } if stopped == *handle));
        }
        Ok(())
    }

    #[java_class(name = "test/RecordingPlayListener", implements("org/kwis/msp/media/PlayListener"), public)]
    struct RecordingPlayListener {
        #[field(public)]
        events: ClassInstanceRef<Vector>,
    }

    #[java_methods]
    impl RecordingPlayListener {
        #[method(constructor, public)]
        async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
            let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
            let events = jvm.new_class("java/util/Vector", "()V", ()).await?;
            jvm.put_field(&this, "test/RecordingPlayListener", "events", "Ljava/util/Vector;", events)
                .await
        }

        #[method(public)]
        async fn play_update(
            jvm: &Jvm,
            _: &mut WieJvmContext,
            this: ClassInstanceRef<Self>,
            _clip: ClassInstanceRef<Clip>,
            event: i32,
            _parm: i32,
        ) -> JvmResult<()> {
            let events: ClassInstanceRef<Vector> = jvm.get_field(&this, "test/RecordingPlayListener", "events", "Ljava/util/Vector;").await?;
            let event = jvm.new_class("java/lang/Integer", "(I)V", (event,)).await?;
            jvm.invoke_virtual(&events, "java/util/Vector", "addElement", "(Ljava/lang/Object;)V", (event,))
                .await
        }
    }

    async fn take_events(jvm: &Jvm, listener: &ClassInstanceRef<RecordingPlayListener>) -> JvmResult<Vec<i32>> {
        let events: ClassInstanceRef<Vector> = jvm
            .get_field(listener, "test/RecordingPlayListener", "events", "Ljava/util/Vector;")
            .await?;
        let count: i32 = jvm.invoke_virtual(&events, "java/util/Vector", "size", "()I", ()).await?;
        let mut result = Vec::new();
        for index in 0..count {
            let event: ClassInstanceRef<Object> = jvm
                .invoke_virtual(&events, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (index,))
                .await?;
            result.push(jvm.invoke_virtual(&event, "java/lang/Integer", "intValue", "()I", ()).await?);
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

    #[test]
    fn test_clip_listener_receives_playback_events() -> Result<()> {
        let clock = TestClock::new();
        let platform = TestPlatform::with_clock(clock.clone());
        run_jvm_test_with_system(
            Box::new([
                wie_midp::get_protos().into(),
                get_protos().into(),
                Box::new([RecordingPlayListener::as_proto()]),
            ]),
            Box::new(platform),
            move |jvm, system| async move {
                // A mobile-standard SMAF track with one note ending after 100 ms.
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
                jvm.store_array(&data, 0, cast_slice::<u8, i8>(&smaf).iter().copied()).await?;
                let r#type: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "audio/test").await?.into();
                let clip: ClassInstanceRef<Clip> = jvm
                    .new_class("org/kwis/msp/media/Clip", "(Ljava/lang/String;[B)V", (r#type, data.clone()))
                    .await?
                    .into();
                let listener: ClassInstanceRef<RecordingPlayListener> = jvm.new_class("test/RecordingPlayListener", "()V", ()).await?.into();
                let _: () = jvm
                    .invoke_virtual(
                        &clip,
                        "org/kwis/msp/media/Clip",
                        "setListener",
                        "(Lorg/kwis/msp/media/PlayListener;)V",
                        (listener.clone(),),
                    )
                    .await?;
                let player = "org/kwis/msp/media/Player";
                let clip_call = "(Lorg/kwis/msp/media/Clip;)Z";

                // A single pass reports its end once the track duration has elapsed.
                let played: bool = jvm
                    .invoke_static(player, "play", "(Lorg/kwis/msp/media/Clip;Z)Z", (clip.clone(), false))
                    .await?;
                assert!(played);
                advance(&jvm, &system, &clock, 99).await?;
                assert_eq!(take_events(&jvm, &listener).await?, [START]);
                advance(&jvm, &system, &clock, 100).await?;
                assert_eq!(take_events(&jvm, &listener).await?, [END_OF_DATA]);
                assert!(!jvm.invoke_static::<_, bool>(player, "stop", clip_call, (clip.clone(),)).await?);

                // A pause retires the pending end, and a resume restarts the pass.
                let _: bool = jvm
                    .invoke_static(player, "play", "(Lorg/kwis/msp/media/Clip;Z)Z", (clip.clone(), false))
                    .await?;
                advance(&jvm, &system, &clock, 150).await?;
                assert!(jvm.invoke_static::<_, bool>(player, "pause", clip_call, (clip.clone(),)).await?);
                assert!(!jvm.invoke_static::<_, bool>(player, "pause", clip_call, (clip.clone(),)).await?);
                advance(&jvm, &system, &clock, 300).await?;
                assert_eq!(take_events(&jvm, &listener).await?, [START, PAUSE]);
                assert!(jvm.invoke_static::<_, bool>(player, "resume", clip_call, (clip.clone(),)).await?);
                assert!(!jvm.invoke_static::<_, bool>(player, "resume", clip_call, (clip.clone(),)).await?);
                advance(&jvm, &system, &clock, 399).await?;
                assert_eq!(take_events(&jvm, &listener).await?, [RESUME]);
                advance(&jvm, &system, &clock, 400).await?;
                assert_eq!(take_events(&jvm, &listener).await?, [END_OF_DATA]);

                // Replacing the data ends the playback without reporting its end.
                let _: bool = jvm
                    .invoke_static(player, "play", "(Lorg/kwis/msp/media/Clip;Z)Z", (clip.clone(), false))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&clip, "org/kwis/msp/media/Clip", "setBuffer", "([BI)V", (data, smaf.len() as i32))
                    .await?;
                advance(&jvm, &system, &clock, 600).await?;
                assert_eq!(take_events(&jvm, &listener).await?, [START]);
                assert!(!jvm.invoke_static::<_, bool>(player, "stop", clip_call, (clip.clone(),)).await?);

                // The BaseClip overloads act on clips, and a removed listener receives nothing.
                let base_clip_call = "(Lorg/kwis/msp/media/BaseClip;)Z";
                let _: bool = jvm
                    .invoke_static(player, "play", "(Lorg/kwis/msp/media/BaseClip;Z)Z", (clip.clone(), true))
                    .await?;
                assert!(jvm.invoke_static::<_, bool>(player, "stop", base_clip_call, (clip.clone(),)).await?);
                assert_eq!(take_events(&jvm, &listener).await?, [START, STOP]);
                let _: () = jvm
                    .invoke_virtual(
                        &clip,
                        "org/kwis/msp/media/Clip",
                        "setListener",
                        "(Lorg/kwis/msp/media/PlayListener;)V",
                        (ClassInstanceRef::<RecordingPlayListener>::new(None),),
                    )
                    .await?;
                let _: bool = jvm
                    .invoke_static(player, "play", "(Lorg/kwis/msp/media/Clip;Z)Z", (clip.clone(), false))
                    .await?;
                advance(&jvm, &system, &clock, 700).await?;
                assert_eq!(take_events(&jvm, &listener).await?, []);

                Ok(())
            },
        )
    }
}
