use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::{
    lcdui::{Card, Display, Graphics},
    lwc::Component,
};

// Height of the emulated handset's annunciator strip at the top of the display.
const ANNUNCIATOR_HEIGHT: i32 = 20;

// class org.kwis.msp.lwc.AnnunciatorComponent
#[java_class(name = "org/kwis/msp/lwc/AnnunciatorComponent", extends = "org/kwis/msp/lwc/ShellComponent", public)]
pub struct AnnunciatorComponent {
    #[field(private)]
    bTrans: bool,
}

#[java_methods]
impl AnnunciatorComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<AnnunciatorComponent>, transparent: bool) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.AnnunciatorComponent::<init>({this:?}, {transparent})");

        let display: ClassInstanceRef<Display> = jvm
            .invoke_static("org/kwis/msp/lcdui/Display", "getDefaultDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
            .await?;
        let width: i32 = jvm.invoke_virtual(&display, "org/kwis/msp/lcdui/Display", "getWidth", "()I", ()).await?;
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/ShellComponent",
                "<init>",
                "(IIII)V",
                (0, 0, width, ANNUNCIATOR_HEIGHT),
            )
            .await?;

        jvm.put_field(&mut this, "org/kwis/msp/lwc/AnnunciatorComponent", "bTrans", "Z", transparent)
            .await
    }

    #[method(public)]
    async fn show(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.AnnunciatorComponent::show({this:?})");

        // A transparent annunciator overlaps the application's cards, so only an opaque one takes the top of the display from them.
        if jvm.get_field(&this, "org/kwis/msp/lwc/AnnunciatorComponent", "bTrans", "Z").await? {
            return Ok(());
        }

        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "validate", "()V", ()).await?;
        let card: ClassInstanceRef<Card> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cd", "Lorg/kwis/msp/lcdui/Card;")
            .await?;
        let display: ClassInstanceRef<Display> = jvm
            .invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "getDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
            .await?;
        // The javadoc leaves the values of `where` undefined; docking ignores it.
        jvm.invoke_virtual(
            &display,
            "org/kwis/msp/lcdui/Display",
            "setDockedCard",
            "(Lorg/kwis/msp/lcdui/Card;I)V",
            (card, 0),
        )
        .await
    }

    #[method(public)]
    async fn hide(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.AnnunciatorComponent::hide({this:?})");

        Err(jvm.exception("java/lang/IllegalStateException", "annunciator cannot be hidden").await)
    }

    #[method(name = "addComponent", public)]
    async fn add_component_index(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        component: ClassInstanceRef<Component>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.AnnunciatorComponent::addComponent({this:?}, {index}, {component:?})");

        Err(jvm.exception("java/lang/IllegalStateException", "annunciator has no children").await)
    }

    #[method(public)]
    async fn remove_component(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.AnnunciatorComponent::removeComponent({this:?}, {component:?})");

        Err(jvm.exception("java/lang/IllegalStateException", "annunciator has no children").await)
    }

    #[method(protected)]
    async fn paint(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.AnnunciatorComponent::paint({this:?}, {graphics:?})");

        let width: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "w", "I").await?;
        let height: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "h", "I").await?;
        let _: () = jvm
            .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (0x000000,))
            .await?;
        jvm.invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "fillRect", "(IIII)V", (0, 0, width, height))
            .await
    }
}
