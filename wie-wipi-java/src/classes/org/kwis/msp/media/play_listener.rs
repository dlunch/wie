use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::media::Clip;

pub const ERROR: i32 = -1;
pub const END_OF_DATA: i32 = 1;
pub const START: i32 = 2;
pub const STOP: i32 = 3;
pub const PAUSE: i32 = 4;
pub const RESUME: i32 = 5;
pub const RECORD: i32 = 6;
pub const FULL_OF_DATA: i32 = 7;

// interface org.kwis.msp.media.PlayListener
#[java_class(name = "org/kwis/msp/media/PlayListener", public, interface, abstract)]
pub struct PlayListener {
    #[field(public, static, final)]
    ERROR: i32,
    #[field(public, static, final)]
    END_OF_DATA: i32,
    #[field(public, static, final)]
    START: i32,
    #[field(public, static, final)]
    STOP: i32,
    #[field(public, static, final)]
    PAUSE: i32,
    #[field(public, static, final)]
    RESUME: i32,
    #[field(public, static, final)]
    RECORD: i32,
    #[field(public, static, final)]
    FULL_OF_DATA: i32,
}

#[java_methods]
impl PlayListener {
    #[method(public)]
    async fn play_update(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        clip: ClassInstanceRef<Clip>,
        event: i32,
        parm: i32,
    ) -> JvmResult<()>;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.media.PlayListener::<clinit>()");

        jvm.put_static_field("org/kwis/msp/media/PlayListener", "ERROR", "I", ERROR).await?;
        jvm.put_static_field("org/kwis/msp/media/PlayListener", "END_OF_DATA", "I", END_OF_DATA)
            .await?;
        jvm.put_static_field("org/kwis/msp/media/PlayListener", "START", "I", START).await?;
        jvm.put_static_field("org/kwis/msp/media/PlayListener", "STOP", "I", STOP).await?;
        jvm.put_static_field("org/kwis/msp/media/PlayListener", "PAUSE", "I", PAUSE).await?;
        jvm.put_static_field("org/kwis/msp/media/PlayListener", "RESUME", "I", RESUME).await?;
        jvm.put_static_field("org/kwis/msp/media/PlayListener", "RECORD", "I", RECORD).await?;
        jvm.put_static_field("org/kwis/msp/media/PlayListener", "FULL_OF_DATA", "I", FULL_OF_DATA)
            .await?;

        Ok(())
    }
}
