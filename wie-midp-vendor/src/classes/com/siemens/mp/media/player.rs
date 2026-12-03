use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::com::siemens::mp::media::PlayerListener;

// interface com.siemens.mp.media.Player
#[java_class(
    name = "com/siemens/mp/media/Player",
    implements("com/siemens/mp/media/Controllable"),
    public,
    interface,
    abstract
)]
pub struct Player;

#[java_methods]
impl Player {
    #[method(public)]
    async fn realize(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()>;

    #[method(public)]
    async fn prefetch(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()>;

    #[method(public)]
    async fn start(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()>;

    #[method(public)]
    async fn stop(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()>;

    #[method(public)]
    async fn deallocate(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()>;

    #[method(public)]
    async fn close(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<()>;

    #[method(public)]
    async fn get_state(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i32>;

    #[method(public)]
    async fn set_loop_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, count: i32) -> Result<()>;

    #[method(public)]
    async fn add_player_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<PlayerListener>,
    ) -> Result<()>;
}
