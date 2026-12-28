use alloc::format;

use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::{
    lcdui::{Display, Graphics},
    lwc::TextComponent,
};

// class org.kwis.msp.lwc.TextComponent$ModeViewer
#[java_class(name = "org/kwis/msp/lwc/TextComponent$ModeViewer", extends = "org/kwis/msp/lcdui/Card", public)]
pub struct ModeViewer;

#[java_methods]
impl ModeViewer {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        text: ClassInstanceRef<TextComponent>,
        display: ClassInstanceRef<Display>,
    ) -> JvmResult<()> {
        let log = format!("org.kwis.msp.lwc.TextComponent$ModeViewer::<init>({this:?}, {text:?}, {display:?})");
        tracing::debug!("{log}");

        let (width, height) = Display::default_card_size(jvm, &display).await?;
        jvm.invoke_special(
            &this,
            "org/kwis/msp/lcdui/Card",
            "<init>",
            "(Lorg/kwis/msp/lcdui/Display;IIIIZ)V",
            (display, 0, 0, width, height, true),
        )
        .await
    }

    #[method(protected)]
    async fn paint(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.TextComponent$ModeViewer::paint({this:?}, {graphics:?})");

        // Text is typed in the host's input dialog, so there is no handset input mode to show.
        Ok(())
    }

    #[method(protected)]
    async fn key_notify(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, kind: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lwc.TextComponent$ModeViewer::keyNotify({this:?}, {kind}, {key})");

        // CardCanvas continues to the card below when a card returns true.
        Ok(true)
    }
}
