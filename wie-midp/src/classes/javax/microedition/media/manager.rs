use jvm::{Array, ClassInstanceRef, Jvm, Result, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{io::InputStream, lang::String};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::media::Player;

// class javax.microedition.media.Manager
#[java_class(name = "javax/microedition/media/Manager", public, final)]
pub struct Manager;

#[java_methods]
impl Manager {
    #[method(public, static)]
    async fn create_player(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        stream: ClassInstanceRef<InputStream>,
        r#type: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Player>> {
        tracing::debug!("javax.microedition.media.Manager::createPlayer({stream:?}, {type:?})");

        if stream.is_null() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Null stream").await);
        }

        Ok(jvm
            .new_class("net/wie/SequencePlayer", "(Ljava/io/InputStream;Ljava/lang/String;)V", (stream, r#type))
            .await?
            .into())
    }

    // Players are created from streams only, so no locator protocol is supported.
    #[method(name = "createPlayer", public, static)]
    async fn create_player_from_locator(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        locator: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Player>> {
        tracing::debug!("javax.microedition.media.Manager::createPlayer({locator:?})");

        Err(jvm.exception("javax/microedition/media/MediaException", "Unsupported locator").await)
    }

    #[method(public, static)]
    async fn get_supported_protocols(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        content_type: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Array<String>>> {
        tracing::debug!("javax.microedition.media.Manager::getSupportedProtocols({content_type:?})");

        Ok(jvm.instantiate_array("Ljava/lang/String;", 0).await?.into())
    }

    #[method(public, static)]
    async fn play_tone(_jvm: &Jvm, _context: &mut WieJvmContext, note: i32, duration: i32, volume: i32) -> Result<()> {
        tracing::warn!("stub javax.microedition.media.Manager::playTone({note}, {duration}, {volume})");

        Ok(())
    }

    #[method(public, static)]
    async fn get_supported_content_types(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        protocol: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Array<String>>> {
        tracing::debug!("javax.microedition.media.Manager::getSupportedContentTypes({protocol:?})");

        if !protocol.is_null() {
            return Ok(jvm.instantiate_array("Ljava/lang/String;", 0).await?.into());
        }

        let content_types = [
            "application/vnd.smaf",
            "audio/midi",
            "audio/mid",
            "audio/x-midi",
            "audio/x-mid",
            "audio/x-wav",
            "audio/wav",
        ];
        let types = jvm.instantiate_array("Ljava/lang/String;", content_types.len()).await?;
        for (index, content_type) in content_types.into_iter().enumerate() {
            let content_type = JavaLangString::from_rust_string(jvm, content_type).await?;
            jvm.store_array(&types, index, [content_type]).await?;
        }
        Ok(types.into())
    }
}

#[cfg(test)]
mod test {
    extern crate std;

    use alloc::{boxed::Box, sync::Arc, vec::Vec};
    use std::sync::Mutex;

    use jvm::{Array, ClassInstanceRef, JavaError, Result as JvmResult, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::{TestPlatform, run_jvm_test, run_jvm_test_with_system};
    use wie_backend::{AudioCommand, AudioEventData, TimedAudioEvent};
    use wie_util::Result;

    use crate::{classes::javax::microedition::media::Player, get_protos};

    #[test]
    fn supported_content_types_match_player_creation() -> Result<()> {
        run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            let content_types: ClassInstanceRef<Array<String>> = jvm
                .invoke_static(
                    "javax/microedition/media/Manager",
                    "getSupportedContentTypes",
                    "(Ljava/lang/String;)[Ljava/lang/String;",
                    (None,),
                )
                .await?;
            let length = jvm.array_length(&content_types).await?;
            let content_types: Vec<ClassInstanceRef<String>> = jvm.load_array(&content_types, 0, length).await?;
            let mut content_type_strings = Vec::new();
            for content_type in &content_types {
                content_type_strings.push(JavaLangString::to_rust_string(&jvm, content_type).await?);
            }
            assert_eq!(
                content_type_strings,
                [
                    "application/vnd.smaf",
                    "audio/midi",
                    "audio/mid",
                    "audio/x-midi",
                    "audio/x-mid",
                    "audio/x-wav",
                    "audio/wav"
                ]
            );
            for protocol in ["http", "file", "", "unknown"] {
                let protocol = JavaLangString::from_rust_string(&jvm, protocol).await?;
                let types: ClassInstanceRef<Array<String>> = jvm
                    .invoke_static(
                        "javax/microedition/media/Manager",
                        "getSupportedContentTypes",
                        "(Ljava/lang/String;)[Ljava/lang/String;",
                        (protocol,),
                    )
                    .await?;
                assert_eq!(jvm.array_length(&types).await?, 0);
            }
            for (content_type, content_type_string) in content_types.into_iter().zip(content_type_strings) {
                // An empty SMAF stream loads as an empty sequence, while MIDI and WAV need at least a header.
                let bytes: &[u8] = match content_type_string.as_str() {
                    "application/vnd.smaf" => &[],
                    "audio/x-wav" | "audio/wav" => b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\0\0\0\0",
                    _ => b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x04\0\xff\x2f\0",
                };
                let data = jvm.instantiate_array("B", bytes.len()).await?;
                jvm.store_array(&data, 0, bytes.iter().map(|&byte| byte as i8)).await?;
                let stream = jvm.new_class("java/io/ByteArrayInputStream", "([B)V", (data,)).await?;
                let player: ClassInstanceRef<Player> = jvm
                    .invoke_static(
                        "javax/microedition/media/Manager",
                        "createPlayer",
                        "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/microedition/media/Player;",
                        (stream, content_type),
                    )
                    .await?;
                let player_content_type: ClassInstanceRef<String> = jvm
                    .invoke_virtual(&player, "javax/microedition/media/Player", "getContentType", "()Ljava/lang/String;", ())
                    .await?;
                assert_eq!(JavaLangString::to_rust_string(&jvm, &player_content_type).await?, content_type_string);
            }
            Ok(())
        })
    }

    #[test]
    fn null_stream_is_rejected() -> Result<()> {
        run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            let content_type = JavaLangString::from_rust_string(&jvm, "audio/midi").await?;
            let result: JvmResult<ClassInstanceRef<Player>> = jvm
                .invoke_static(
                    "javax/microedition/media/Manager",
                    "createPlayer",
                    "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/microedition/media/Player;",
                    (None, content_type),
                )
                .await;
            let Err(JavaError::JavaException(exception)) = result else {
                panic!("created a player from a null stream")
            };
            assert!(jvm.is_instance(&*exception, "java/lang/IllegalArgumentException"));
            Ok(())
        })
    }

    #[test]
    fn null_type_wav_stream_plays_pcm() {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let recorded = commands.clone();
        let platform = TestPlatform::new().with_audio_handler(move |command| recorded.lock().unwrap().push(command));
        let result = run_jvm_test_with_system(Box::new([get_protos().into()]), Box::new(platform), |jvm, _| async move {
            // 16-bit mono PCM at 8 kHz with an unknown chunk before the samples.
            let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0LIST\x02\0\0\0\0\0data\x06\0\0\0".to_vec();
            wav.extend_from_slice(&[0x00, 0x80, 0x00, 0x00, 0xff, 0x7f]);
            let data = jvm.instantiate_array("B", wav.len()).await?;
            jvm.store_array(&data, 0, wav.iter().map(|&byte| byte as i8)).await?;
            let stream = jvm.new_class("java/io/ByteArrayInputStream", "([B)V", (data,)).await?;
            let player: ClassInstanceRef<Player> = jvm
                .invoke_static(
                    "javax/microedition/media/Manager",
                    "createPlayer",
                    "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/microedition/media/Player;",
                    (stream, None),
                )
                .await?;
            let content_type: ClassInstanceRef<String> = jvm
                .invoke_virtual(&player, "javax/microedition/media/Player", "getContentType", "()Ljava/lang/String;", ())
                .await?;
            assert_eq!(JavaLangString::to_rust_string(&jvm, &content_type).await?, "audio/x-wav");
            let _: () = jvm.invoke_virtual(&player, "javax/microedition/media/Player", "start", "()V", ()).await?;
            Ok(())
        });
        result.unwrap();

        let commands = commands.lock().unwrap();
        let [AudioCommand::Play { sequence, .. }] = commands.as_slice() else {
            panic!("expected one playback, got {commands:?}")
        };
        assert_eq!(sequence.duration, 1);
        assert!(matches!(
            sequence.events.as_slice(),
            [TimedAudioEvent {
                time: 0,
                data: AudioEventData::Wave { channels: 1, sampling_rate: 8000, samples },
            }] if samples == &[i16::MIN, 0, i16::MAX]
        ));
    }
}
