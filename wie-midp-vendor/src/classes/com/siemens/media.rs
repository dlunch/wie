use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::media::Player as MidpPlayer;

const MIDP_MANAGER: &str = "javax/microedition/media/Manager";
const MIDP_PLAYER: &str = "javax/microedition/media/Player";
const PLAYER_ADAPTER: &str = "net/wie/siemens/MediaPlayer";

#[java_class(name = "com/siemens/mp/media/Manager", public)]
pub struct Manager;

#[java_methods]
impl Manager {
    #[method(public, static)]
    async fn create_player(jvm: &Jvm, _: &mut WieJvmContext, locator: ClassInstanceRef<String>) -> JvmResult<ClassInstanceRef<Player>> {
        let player: ClassInstanceRef<MidpPlayer> = jvm
            .invoke_static(
                MIDP_MANAGER,
                "createPlayer",
                "(Ljava/lang/String;)Ljavax/microedition/media/Player;",
                (locator,),
            )
            .await?;
        Ok(jvm
            .new_class(PLAYER_ADAPTER, "(Ljavax/microedition/media/Player;)V", (player,))
            .await?
            .into())
    }

    #[method(public, static)]
    async fn get_supported_content_types(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        protocol: ClassInstanceRef<String>,
    ) -> JvmResult<ClassInstanceRef<Array<String>>> {
        jvm.invoke_static(
            MIDP_MANAGER,
            "getSupportedContentTypes",
            "(Ljava/lang/String;)[Ljava/lang/String;",
            (protocol,),
        )
        .await
    }
}

#[java_class(name = "com/siemens/mp/media/Player", public, interface, abstract)]
pub struct Player;

#[java_methods]
impl Player {
    #[method(public)]
    async fn get_state(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32>;
    #[method(public)]
    async fn realize(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()>;
    #[method(public)]
    async fn prefetch(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()>;
    #[method(public)]
    async fn start(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()>;
    #[method(public)]
    async fn stop(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()>;
}

#[java_class(name = "net/wie/siemens/MediaPlayer", implements("com/siemens/mp/media/Player"), public)]
pub struct PlayerAdapter {
    #[field(private)]
    delegate: ClassInstanceRef<MidpPlayer>,
}

impl PlayerAdapter {
    async fn delegate(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<MidpPlayer>> {
        jvm.get_field(this, PLAYER_ADAPTER, "delegate", "Ljavax/microedition/media/Player;").await
    }
}

#[java_methods]
impl PlayerAdapter {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, delegate: ClassInstanceRef<MidpPlayer>) -> JvmResult<()> {
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, PLAYER_ADAPTER, "delegate", "Ljavax/microedition/media/Player;", delegate)
            .await
    }

    #[method(public)]
    async fn get_state(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        jvm.invoke_virtual(&Self::delegate(jvm, &this).await?, MIDP_PLAYER, "getState", "()I", ())
            .await
    }

    #[method(public)]
    async fn realize(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        jvm.invoke_virtual(&Self::delegate(jvm, &this).await?, MIDP_PLAYER, "realize", "()V", ())
            .await
    }

    #[method(public)]
    async fn prefetch(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        jvm.invoke_virtual(&Self::delegate(jvm, &this).await?, MIDP_PLAYER, "prefetch", "()V", ())
            .await
    }

    #[method(public)]
    async fn start(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        jvm.invoke_virtual(&Self::delegate(jvm, &this).await?, MIDP_PLAYER, "start", "()V", ())
            .await
    }

    #[method(public)]
    async fn stop(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        jvm.invoke_virtual(&Self::delegate(jvm, &this).await?, MIDP_PLAYER, "stop", "()V", ())
            .await
    }
}
