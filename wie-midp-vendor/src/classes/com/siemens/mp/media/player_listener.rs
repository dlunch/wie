use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::{Object, String};

use wie_jvm_support::WieJvmContext;

use crate::classes::com::siemens::mp::media::Player;

// interface com.siemens.mp.media.PlayerListener
#[java_class(name = "com/siemens/mp/media/PlayerListener", public, interface, abstract)]
pub struct PlayerListener;

#[java_methods]
impl PlayerListener {
    #[method(public)]
    async fn player_update(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        player: ClassInstanceRef<Player>,
        event: ClassInstanceRef<String>,
        event_data: ClassInstanceRef<Object>,
    ) -> Result<()>;
}
