use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::media::Player as MidpPlayer;

use crate::classes::com::siemens::mp::media::{Control, PlayerListener};

// Siemens Player backed by a MIDP Player.
// class net.wie.SiemensPlayer
#[java_class(name = "net/wie/SiemensPlayer", implements("com/siemens/mp/media/Player"), public)]
pub struct SiemensPlayer {
    #[field(private)]
    player: ClassInstanceRef<MidpPlayer>,
}

#[java_methods]
impl SiemensPlayer {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, player: ClassInstanceRef<MidpPlayer>) -> Result<()> {
        tracing::debug!("net.wie.SiemensPlayer::<init>({this:?}, {player:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, "net/wie/SiemensPlayer", "player", "Ljavax/microedition/media/Player;", player)
            .await
    }

    #[method(public)]
    async fn realize(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SiemensPlayer::realize({this:?})");

        let player = Self::player(jvm, &this).await?;
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "realize", "()V", ()).await
    }

    #[method(public)]
    async fn prefetch(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SiemensPlayer::prefetch({this:?})");

        let player = Self::player(jvm, &this).await?;
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "prefetch", "()V", ())
            .await
    }

    #[method(public)]
    async fn start(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SiemensPlayer::start({this:?})");

        let player = Self::player(jvm, &this).await?;
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "start", "()V", ()).await
    }

    #[method(public)]
    async fn stop(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SiemensPlayer::stop({this:?})");

        let player = Self::player(jvm, &this).await?;
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "stop", "()V", ()).await
    }

    #[method(public)]
    async fn deallocate(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SiemensPlayer::deallocate({this:?})");

        let player = Self::player(jvm, &this).await?;
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "deallocate", "()V", ())
            .await
    }

    #[method(public)]
    async fn close(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()> {
        tracing::debug!("net.wie.SiemensPlayer::close({this:?})");

        let player = Self::player(jvm, &this).await?;
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "close", "()V", ()).await
    }

    #[method(public)]
    async fn get_state(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i32> {
        tracing::debug!("net.wie.SiemensPlayer::getState({this:?})");

        let player = Self::player(jvm, &this).await?;
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "getState", "()I", ())
            .await
    }

    #[method(public)]
    async fn set_loop_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, count: i32) -> Result<()> {
        tracing::debug!("net.wie.SiemensPlayer::setLoopCount({this:?}, {count})");

        let player = Self::player(jvm, &this).await?;
        jvm.invoke_virtual(&player, "javax/microedition/media/Player", "setLoopCount", "(I)V", (count,))
            .await
    }

    // The MIDP players deliver no events, so there is nothing to forward to a Siemens listener.
    #[method(public)]
    async fn add_player_listener(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<PlayerListener>,
    ) -> Result<()> {
        tracing::warn!("stub net.wie.SiemensPlayer::addPlayerListener({this:?}, {listener:?})");

        Ok(())
    }

    // The MIDP players expose no controls, so there is none to wrap as a Siemens control.
    #[method(public)]
    async fn get_control(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        control_type: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<Control>> {
        tracing::warn!("stub net.wie.SiemensPlayer::getControl({this:?}, {control_type:?})");

        Ok(None.into())
    }

    async fn player(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> Result<ClassInstanceRef<MidpPlayer>> {
        jvm.get_field(this, "net/wie/SiemensPlayer", "player", "Ljavax/microedition/media/Player;")
            .await
    }
}
