use jvm::{Array, ClassInstanceRef, JavaError, Jvm, Result, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{io::InputStream, lang::String};

use wie_jvm_support::{JvmSupport, WieJvmContext};
use wie_midp::classes::javax::microedition::media::Player as MidpPlayer;

use crate::classes::com::siemens::mp::media::Player;

// Players come from the MIDP Manager and are wrapped so they implement the Siemens Player interface.
// class com.siemens.mp.media.Manager
#[java_class(name = "com/siemens/mp/media/Manager", public)]
pub struct Manager;

#[java_methods]
impl Manager {
    #[method(public, static)]
    async fn create_player(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        stream: ClassInstanceRef<InputStream>,
        r#type: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Player>> {
        tracing::debug!("com.siemens.mp.media.Manager::createPlayer({stream:?}, {type:?})");

        let player = jvm
            .invoke_static(
                "javax/microedition/media/Manager",
                "createPlayer",
                "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/microedition/media/Player;",
                (stream, r#type),
            )
            .await;
        Self::wrap(jvm, player).await
    }

    #[method(name = "createPlayer", public, static)]
    async fn create_player_from_locator(jvm: &Jvm, _: &mut WieJvmContext, locator: ClassInstanceRef<String>) -> Result<ClassInstanceRef<Player>> {
        tracing::debug!("com.siemens.mp.media.Manager::createPlayer({locator:?})");

        // Inferred from Siemens apps: a locator without a URI scheme is a JAR resource from the root, `/` optional, typed by its extension.
        let name = JavaLangString::to_rust_string(jvm, &locator).await?;
        if !name.contains(':') {
            let extension = name.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase());
            let content_type = match extension.as_deref() {
                Some("mid" | "midi") => "audio/midi",
                Some("mmf") => "application/vnd.smaf",
                _ => return Err(jvm.exception("com/siemens/mp/media/MediaException", "Unsupported media type").await),
            };
            let Some(stream) = JvmSupport::open_resource(jvm, &name).await? else {
                return Err(jvm.exception("java/io/IOException", "Resource not found").await);
            };
            let content_type = JavaLangString::from_rust_string(jvm, content_type).await?;
            return jvm
                .invoke_static(
                    "com/siemens/mp/media/Manager",
                    "createPlayer",
                    "(Ljava/io/InputStream;Ljava/lang/String;)Lcom/siemens/mp/media/Player;",
                    (stream, content_type),
                )
                .await;
        }

        let player = jvm
            .invoke_static(
                "javax/microedition/media/Manager",
                "createPlayer",
                "(Ljava/lang/String;)Ljavax/microedition/media/Player;",
                (locator,),
            )
            .await;
        Self::wrap(jvm, player).await
    }

    #[method(public, static)]
    async fn get_supported_content_types(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        protocol: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Array<String>>> {
        tracing::debug!("com.siemens.mp.media.Manager::getSupportedContentTypes({protocol:?})");

        jvm.invoke_static(
            "javax/microedition/media/Manager",
            "getSupportedContentTypes",
            "(Ljava/lang/String;)[Ljava/lang/String;",
            (protocol,),
        )
        .await
    }

    // Apps catch the Siemens MediaException, so the MIDP one is rethrown as it.
    async fn wrap(jvm: &Jvm, player: Result<ClassInstanceRef<MidpPlayer>>) -> Result<ClassInstanceRef<Player>> {
        let player = match player {
            Err(JavaError::JavaException(exception)) if jvm.is_instance(&*exception, "javax/microedition/media/MediaException") => {
                let message: ClassInstanceRef<String> = jvm
                    .invoke_virtual(&exception, "java/lang/Throwable", "getMessage", "()Ljava/lang/String;", ())
                    .await?;
                let message = JavaLangString::to_rust_string(jvm, &message).await?;
                return Err(jvm.exception("com/siemens/mp/media/MediaException", &message).await);
            }
            player => player?,
        };

        Ok(jvm
            .new_class("net/wie/SiemensPlayer", "(Ljavax/microedition/media/Player;)V", (player,))
            .await?
            .into())
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, JavaError, Result, runtime::JavaLangString};
    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation};

    use crate::classes::com::siemens::mp::media::Player;

    #[test]
    fn locators_resolve_jar_resources_and_failures_throw_the_siemens_exception() {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |_, system| async move {
            system.filesystem().add_virtual(
                "media.jar",
                include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/media.jar")).to_vec(),
            );
            let jvm = JvmSupport::new_jvm(
                &system,
                Some("media.jar"),
                Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]),
                &[],
                RustJavaJvmImplementation,
            )
            .await
            .unwrap();

            // The extension picks the content type of a JAR resource.
            for (locator, exception) in [
                ("tone.mmf", None),
                ("/tone.mmf", None),
                ("theme.mid", None),
                ("missing.mmf", Some("java/io/IOException")),
                ("http://example.com/tone.mmf", Some("com/siemens/mp/media/MediaException")),
            ] {
                let locator_string = JavaLangString::from_rust_string(&jvm, locator).await?;
                let result: Result<ClassInstanceRef<Player>> = jvm
                    .invoke_static(
                        "com/siemens/mp/media/Manager",
                        "createPlayer",
                        "(Ljava/lang/String;)Lcom/siemens/mp/media/Player;",
                        (locator_string,),
                    )
                    .await;
                match (result, exception) {
                    (Ok(player), None) => {
                        assert!(jvm.is_instance(&**player, "com/siemens/mp/media/Player"), "{locator}");
                        let _: () = jvm.invoke_virtual(&player, "com/siemens/mp/media/Player", "start", "()V", ()).await?;
                    }
                    (Err(JavaError::JavaException(thrown)), Some(class)) => assert!(jvm.is_instance(&*thrown, class), "{locator}"),
                    _ => panic!("unexpected createPlayer outcome for {locator}"),
                }
            }

            Ok(())
        })
        .unwrap();
    }
}
