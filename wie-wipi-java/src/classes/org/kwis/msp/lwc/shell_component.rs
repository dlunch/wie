use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::{
    lcdui::{Card, Display},
    lwc::Component,
};

// class org.kwis.msp.lwc.ShellComponent
#[java_class(name = "org/kwis/msp/lwc/ShellComponent", extends = "org/kwis/msp/lwc/ContainerComponent", public)]
pub struct ShellComponent {
    #[field(protected)]
    cd: ClassInstanceRef<Card>,
    #[field(protected)]
    cmpTitle: ClassInstanceRef<Component>,
    #[field(protected)]
    cmpWork: ClassInstanceRef<Component>,
    #[field(protected)]
    cmpCommand: ClassInstanceRef<Component>,
    #[field(private)]
    m_grabCommand: bool,
}

#[java_methods]
impl ShellComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::<init>({this:?})");

        let display: ClassInstanceRef<Display> = jvm
            .invoke_static("org/kwis/msp/lcdui/Display", "getDefaultDisplay", "()Lorg/kwis/msp/lcdui/Display;", [])
            .await?;
        let (width, height) = Display::default_card_size(jvm, &display).await?;

        jvm.invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "(IIII)V", (0, 0, width, height))
            .await
    }

    #[method(constructor, public)]
    async fn init_with_size(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::<init>({this:?}, {x}, {y}, {width}, {height})");

        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/ContainerComponent", "<init>", "()V", ())
            .await?;

        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "x", "I", x).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "y", "I", y).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "w", "I", width).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "h", "I", height).await?;

        let card = jvm
            .new_class(
                "org/kwis/msp/lwc/ProxyCard",
                "(Lorg/kwis/msp/lwc/ContainerComponent;IIII)V",
                (this.clone(), x, y, width, height),
            )
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ShellComponent", "cd", "Lorg/kwis/msp/lcdui/Card;", card)
            .await
    }

    #[method(name = "addComponent", public)]
    async fn add_component_index(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        index: i32,
        component: ClassInstanceRef<Component>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::addComponent({this:?}, {index}, {component:?})");
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/ContainerComponent",
                "addComponent",
                "(ILorg/kwis/msp/lwc/Component;)V",
                (index, component.clone()),
            )
            .await?;
        let work: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cmpWork", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        if work.is_null() {
            jvm.put_field(
                &mut this,
                "org/kwis/msp/lwc/ShellComponent",
                "cmpWork",
                "Lorg/kwis/msp/lwc/Component;",
                component,
            )
            .await?;
        }
        Ok(())
    }

    #[method(name = "removeComponent", public)]
    async fn remove_component_index(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, index: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::removeComponent({this:?}, {index})");
        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/ContainerComponent", "removeComponent", "(I)V", (index,))
            .await?;
        for field in ["cmpTitle", "cmpWork", "cmpCommand"] {
            let slot: ClassInstanceRef<Component> = jvm
                .get_field(&this, "org/kwis/msp/lwc/ShellComponent", field, "Lorg/kwis/msp/lwc/Component;")
                .await?;
            if slot.is_null() {
                continue;
            }
            let parent: ClassInstanceRef<Self> = jvm
                .get_field(&slot, "org/kwis/msp/lwc/Component", "parent", "Lorg/kwis/msp/lwc/ContainerComponent;")
                .await?;
            if parent.is_null() {
                jvm.put_field(
                    &mut this,
                    "org/kwis/msp/lwc/ShellComponent",
                    field,
                    "Lorg/kwis/msp/lwc/Component;",
                    ClassInstanceRef::<Component>::from(None),
                )
                .await?;
            }
        }
        Ok(())
    }

    #[method(name = "setTitle", public)]
    async fn set_title_component(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::setTitle({this:?}, {component:?})");
        Self::replace_decoration(jvm, &mut this, "cmpTitle", component).await
    }

    #[method(public)]
    async fn set_command(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
        grab: bool,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::setCommand({this:?}, {component:?}, {grab})");
        Self::replace_decoration(jvm, &mut this, "cmpCommand", component).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ShellComponent", "m_grabCommand", "Z", grab)
            .await
    }

    #[method(public)]
    async fn get_command(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Component>> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::getCommand({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cmpCommand", "Lorg/kwis/msp/lwc/Component;")
            .await
    }

    async fn replace_decoration(jvm: &Jvm, this: &mut ClassInstanceRef<Self>, slot: &str, component: ClassInstanceRef<Component>) -> JvmResult<()> {
        let old: ClassInstanceRef<Component> = jvm
            .get_field(this, "org/kwis/msp/lwc/ShellComponent", slot, "Lorg/kwis/msp/lwc/Component;")
            .await?;
        if !component.is_null() {
            if !old.is_null() && old.equals(&**component)? {
                return Ok(());
            }
            let parent: ClassInstanceRef<Self> = jvm
                .get_field(
                    &component,
                    "org/kwis/msp/lwc/Component",
                    "parent",
                    "Lorg/kwis/msp/lwc/ContainerComponent;",
                )
                .await?;
            if !parent.is_null() {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "child already has a parent").await);
            }
        }
        if !old.is_null() {
            let _: () = jvm
                .invoke_virtual(
                    this,
                    "org/kwis/msp/lwc/ContainerComponent",
                    "removeComponent",
                    "(Lorg/kwis/msp/lwc/Component;)V",
                    (old,),
                )
                .await?;
        }
        if component.is_null() {
            return Ok(());
        }
        let index: i32 = if slot == "cmpTitle" {
            0
        } else {
            jvm.get_field(this, "org/kwis/msp/lwc/ContainerComponent", "ncomp", "I").await?
        };
        // Add directly to the container so decorations never claim the shell's work slot.
        let _: () = jvm
            .invoke_special(
                this,
                "org/kwis/msp/lwc/ContainerComponent",
                "addComponent",
                "(ILorg/kwis/msp/lwc/Component;)V",
                (index, component.clone()),
            )
            .await?;
        jvm.put_field(this, "org/kwis/msp/lwc/ShellComponent", slot, "Lorg/kwis/msp/lwc/Component;", component)
            .await
    }

    #[method(protected)]
    async fn key_notify(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, kind: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::keyNotify({this:?}, {kind}, {key})");
        let command: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cmpCommand", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        let focus: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "cmpFocus", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        if command.is_null() || (!focus.is_null() && command.equals(&**focus)?) {
            return jvm
                .invoke_special(&this, "org/kwis/msp/lwc/ContainerComponent", "keyNotify", "(II)Z", (kind, key))
                .await;
        }
        let grab: bool = jvm.get_field(&this, "org/kwis/msp/lwc/ShellComponent", "m_grabCommand", "Z").await?;
        for component in if grab { [command, focus] } else { [focus, command] } {
            if !component.is_null()
                && jvm
                    .invoke_virtual::<_, bool>(&component, "org/kwis/msp/lwc/Component", "processEvent", "(IIII)Z", (3, kind, key, 0))
                    .await?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[method(public)]
    async fn set_title(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, title: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::setTitle({this:?}, {title:?})");
        let label: ClassInstanceRef<Component> = if title.is_null() {
            None.into()
        } else {
            jvm.new_class("org/kwis/msp/lwc/LabelComponent", "(Ljava/lang/String;)V", (title,))
                .await?
                .into()
        };
        jvm.invoke_virtual(
            &this,
            "org/kwis/msp/lwc/ShellComponent",
            "setTitle",
            "(Lorg/kwis/msp/lwc/Component;)V",
            (label,),
        )
        .await
    }

    #[method(public)]
    async fn get_title(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Component>> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::getTitle({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cmpTitle", "Lorg/kwis/msp/lwc/Component;")
            .await
    }

    #[method(public)]
    async fn set_work_component(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::setWorkComponent({this:?}, {component:?})");
        let old: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cmpWork", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        if !component.is_null() {
            if !old.is_null() && old.equals(&**component)? {
                return Ok(());
            }
            let parent: ClassInstanceRef<Self> = jvm
                .get_field(
                    &component,
                    "org/kwis/msp/lwc/Component",
                    "parent",
                    "Lorg/kwis/msp/lwc/ContainerComponent;",
                )
                .await?;
            if !parent.is_null() {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "child already has a parent").await);
            }
        }
        if !old.is_null() {
            let _: () = jvm
                .invoke_virtual(
                    &this,
                    "org/kwis/msp/lwc/ContainerComponent",
                    "removeComponent",
                    "(Lorg/kwis/msp/lwc/Component;)V",
                    (old,),
                )
                .await?;
        }
        if component.is_null() {
            return Ok(());
        }
        let _: i32 = jvm
            .invoke_virtual(
                &this,
                "org/kwis/msp/lwc/ShellComponent",
                "addComponent",
                "(Lorg/kwis/msp/lwc/Component;)I",
                (component,),
            )
            .await?;
        Ok(())
    }

    #[method(public)]
    async fn show(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::show({this:?})");

        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "validate", "()V", ()).await?;
        let card: ClassInstanceRef<Card> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cd", "Lorg/kwis/msp/lcdui/Card;")
            .await?;
        let display: ClassInstanceRef<Display> = jvm
            .invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "getDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
            .await?;
        jvm.invoke_virtual(
            &display,
            "org/kwis/msp/lcdui/Display",
            "pushCard",
            "(Lorg/kwis/msp/lcdui/Card;)V",
            (card,),
        )
        .await
    }

    #[method(public)]
    async fn hide(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::hide({this:?})");

        let card: ClassInstanceRef<Card> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cd", "Lorg/kwis/msp/lcdui/Card;")
            .await?;
        let display: ClassInstanceRef<Display> = jvm
            .invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "getDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
            .await?;
        let _: bool = jvm
            .invoke_virtual(
                &display,
                "org/kwis/msp/lcdui/Display",
                "removeCard",
                "(Lorg/kwis/msp/lcdui/Card;)Z",
                (card,),
            )
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn get_card(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Card>> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::getCard({this:?})");

        jvm.get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cd", "Lorg/kwis/msp/lcdui/Card;")
            .await
    }

    #[method(name = "repaint", public)]
    async fn repaint_area(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::repaint({this:?}, {x}, {y}, {width}, {height})");

        let card: ClassInstanceRef<Card> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cd", "Lorg/kwis/msp/lcdui/Card;")
            .await?;
        jvm.invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "repaint", "(IIII)V", (x, y, width, height))
            .await
    }

    #[method(public)]
    async fn service_repaints(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::serviceRepaints({this:?})");

        let card: ClassInstanceRef<Card> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cd", "Lorg/kwis/msp/lcdui/Card;")
            .await?;
        jvm.invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "serviceRepaints", "()V", ()).await
    }

    #[method(public)]
    async fn layout(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::layout({this:?})");
        let width: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "w", "I").await?;
        let height: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "h", "I").await?;
        let title: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cmpTitle", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        let mut top = 0;
        if !title.is_null() {
            top = jvm
                .invoke_virtual(&title, "org/kwis/msp/lwc/Component", "getPreferredHeight", "(I)I", (width,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&title, "org/kwis/msp/lwc/Component", "configure", "(IIIII)V", (0, 0, width, top, 3))
                .await?;
        }
        let command: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cmpCommand", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        let mut bottom = height;
        if !command.is_null() {
            let h: i32 = jvm
                .invoke_virtual(&command, "org/kwis/msp/lwc/Component", "getPreferredHeight", "(I)I", (width,))
                .await?;
            bottom -= h;
            let _: () = jvm
                .invoke_virtual(&command, "org/kwis/msp/lwc/Component", "configure", "(IIIII)V", (0, bottom, width, h, 3))
                .await?;
        }
        let work: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ShellComponent", "cmpWork", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        if work.is_null() {
            return Ok(());
        }
        jvm.invoke_virtual(
            &work,
            "org/kwis/msp/lwc/Component",
            "configure",
            "(IIIII)V",
            (0, top, width, (bottom - top).max(0), 3),
        )
        .await
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, JavaError, Jvm, Result as JvmResult, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};

    use rustjava_runtime::classes::java::lang::{Object, String};
    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::{Event, KeyCode};
    use wie_jvm_support::WieJvmContext;
    use wie_midp::classes::{
        javax::microedition::lcdui::Image as MidpImage,
        net::wie::{KeyboardEventType, MIDPKeyCode},
    };
    use wie_util::Result;

    use crate::{
        classes::{
            com::ktf::kfc::{GMenuBar, GTextListener},
            net::wie::{CardCanvas, WIPIKeyCode},
            org::kwis::msp::{
                lcdui::{Card, Display, Graphics, Image},
                lwc::{Command, Component},
            },
        },
        get_protos,
    };

    #[java_class(name = "test/TestShell", extends = "org/kwis/msp/lwc/ShellComponent", public)]
    struct TestShell {
        #[field(private)]
        paintCount: i32,
        #[field(private)]
        lastKey: i32,
        #[field(private)]
        showCount: i32,
        #[field(private)]
        hideCount: i32,
    }

    #[java_methods]
    impl TestShell {
        #[method(protected)]
        async fn paint(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, _: ClassInstanceRef<Graphics>) -> JvmResult<()> {
            let count: i32 = jvm.get_field(&this, "test/TestShell", "paintCount", "I").await?;
            jvm.put_field(&mut this, "test/TestShell", "paintCount", "I", count + 1).await
        }

        #[method(protected)]
        async fn key_notify(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, r#type: i32, key: i32) -> JvmResult<bool> {
            jvm.put_field(&mut this, "test/TestShell", "lastKey", "I", r#type * 1000 + key).await?;
            Ok(false)
        }

        #[method(protected)]
        async fn show_notify(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, show: bool) -> JvmResult<()> {
            assert_eq!(
                jvm.invoke_virtual::<_, bool>(&this, "org/kwis/msp/lwc/Component", "isShown", "()Z", ())
                    .await?,
                show
            );
            let field = if show { "showCount" } else { "hideCount" };
            let count: i32 = jvm.get_field(&this, "test/TestShell", field, "I").await?;
            jvm.put_field(&mut this, "test/TestShell", field, "I", count + 1).await
        }
    }

    #[java_class(name = "test/TestAction", implements("org/kwis/msp/lwc/ActionListener"), public)]
    struct TestAction {
        #[field(private)]
        component: ClassInstanceRef<Component>,
        #[field(private)]
        object: ClassInstanceRef<Object>,
    }

    #[java_methods]
    impl TestAction {
        #[method(public)]
        async fn action(
            jvm: &Jvm,
            _: &mut WieJvmContext,
            mut this: ClassInstanceRef<Self>,
            component: ClassInstanceRef<Component>,
            object: ClassInstanceRef<Object>,
        ) -> JvmResult<()> {
            jvm.put_field(&mut this, "test/TestAction", "component", "Lorg/kwis/msp/lwc/Component;", component)
                .await?;
            jvm.put_field(&mut this, "test/TestAction", "object", "Ljava/lang/Object;", object).await
        }
    }

    #[java_class(name = "test/ShellJlet", extends = "org/kwis/msp/lcdui/Jlet", public)]
    struct ShellJlet;

    #[java_methods]
    impl ShellJlet {}

    #[test]
    fn shell_component_paints_and_receives_keys_through_its_card() -> Result<()> {
        run_jvm_test_with_system(
            Box::new([
                wie_midp::get_protos().into(),
                get_protos().into(),
                Box::new([TestShell::as_proto(), TestAction::as_proto(), ShellJlet::as_proto()]),
            ]),
            Box::new(TestPlatform::new().with_text_input("가나다")),
            |jvm, system| async move {
                let _midlet = jvm.new_class("net/wie/WIPIMIDlet", "()V", ()).await?;
                let jlet = jvm.instantiate_class("test/ShellJlet").await?;
                let _: () = jvm.invoke_special(&jlet, "org/kwis/msp/lcdui/Jlet", "<init>", "()V", ()).await?;
                let display: ClassInstanceRef<Display> = jvm
                    .invoke_static("org/kwis/msp/lcdui/Display", "getDefaultDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
                    .await?;
                let canvas: ClassInstanceRef<CardCanvas> = jvm
                    .get_field(&display, "org/kwis/msp/lcdui/Display", "cardCanvas", "Lnet/wie/CardCanvas;")
                    .await?;

                let shell = jvm.instantiate_class("test/TestShell").await?;
                let _: () = jvm.invoke_special(&shell, "org/kwis/msp/lwc/ShellComponent", "<init>", "()V", ()).await?;

                for dimension in ["getWidth", "getHeight"] {
                    let expected: i32 = jvm.invoke_virtual(&display, "org/kwis/msp/lcdui/Display", dimension, "()I", ()).await?;
                    let actual: i32 = jvm.invoke_virtual(&shell, "org/kwis/msp/lwc/Component", dimension, "()I", ()).await?;
                    assert_eq!(actual, expected);
                }
                assert!(
                    !jvm.invoke_virtual::<_, bool>(&shell, "org/kwis/msp/lwc/Component", "isShown", "()Z", ())
                        .await?
                );

                let _: () = jvm.invoke_virtual(&shell, "org/kwis/msp/lwc/ShellComponent", "show", "()V", ()).await?;
                assert!(
                    jvm.invoke_virtual::<_, bool>(&shell, "org/kwis/msp/lwc/Component", "isShown", "()Z", ())
                        .await?
                );
                assert_eq!(jvm.get_field::<i32>(&shell, "test/TestShell", "showCount", "I").await?, 1);
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&display, "org/kwis/msp/lcdui/Display", "countCard", "()I", ())
                        .await?,
                    1
                );

                let _: () = jvm
                    .invoke_virtual(&shell, "org/kwis/msp/lwc/Component", "serviceRepaints", "()V", ())
                    .await?;
                let paint_count: i32 = jvm.get_field(&shell, "test/TestShell", "paintCount", "I").await?;
                assert!(paint_count > 0);
                let _: () = jvm.invoke_virtual(&shell, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await?;
                let _: () = jvm
                    .invoke_virtual(&shell, "org/kwis/msp/lwc/Component", "serviceRepaints", "()V", ())
                    .await?;
                assert_eq!(jvm.get_field::<i32>(&shell, "test/TestShell", "paintCount", "I").await?, paint_count + 1);

                let _: () = jvm
                    .invoke_virtual(&canvas, "net/wie/CardCanvas", "keyPressed", "(I)V", (MIDPKeyCode::KEY_STAR as i32,))
                    .await?;
                assert_eq!(
                    jvm.get_field::<i32>(&shell, "test/TestShell", "lastKey", "I").await?,
                    KeyboardEventType::KeyPressed as i32 * 1000 + WIPIKeyCode::STAR as i32
                );

                let _: () = jvm.invoke_virtual(&shell, "org/kwis/msp/lwc/ShellComponent", "hide", "()V", ()).await?;
                assert!(
                    !jvm.invoke_virtual::<_, bool>(&shell, "org/kwis/msp/lwc/Component", "isShown", "()Z", ())
                        .await?
                );
                assert_eq!(jvm.get_field::<i32>(&shell, "test/TestShell", "hideCount", "I").await?, 1);
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&display, "org/kwis/msp/lcdui/Display", "countCard", "()I", ())
                        .await?,
                    0
                );

                let display_width: i32 = jvm.invoke_virtual(&display, "org/kwis/msp/lcdui/Display", "getWidth", "()I", ()).await?;
                let whole_display = jvm
                    .new_class("org/kwis/msp/lwc/ProxyCard", "(Lorg/kwis/msp/lwc/ContainerComponent;)V", (shell.clone(),))
                    .await?;
                let transparent = jvm
                    .new_class(
                        "org/kwis/msp/lwc/ProxyCard",
                        "(Lorg/kwis/msp/lwc/ContainerComponent;Z)V",
                        (shell.clone(), true),
                    )
                    .await?;
                let bounded = jvm
                    .new_class(
                        "org/kwis/msp/lwc/ProxyCard",
                        "(Lorg/kwis/msp/lwc/ContainerComponent;IIIIZ)V",
                        (shell.clone(), 1, 2, 30, 40, true),
                    )
                    .await?;
                for (card, expected_width) in [(whole_display, display_width), (transparent, display_width), (bounded, 30)] {
                    let width: i32 = jvm.invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "getWidth", "()I", ()).await?;
                    assert_eq!(width, expected_width);
                }

                let shell_class = "org/kwis/msp/lwc/ShellComponent";
                let form_class = "org/kwis/msp/lwc/FormComponent";
                let text_class = "org/kwis/msp/lwc/TextComponent";
                let tracked_child = shell;
                let shell = jvm.new_class(shell_class, "()V", ()).await?;
                let form = jvm.new_class(form_class, "()V", ()).await?;
                let prefix = JavaLangString::from_rust_string(&jvm, "A").await?;
                let field = jvm
                    .new_class("org/kwis/msp/lwc/TextFieldComponent", "(Ljava/lang/String;I)V", (prefix, 0))
                    .await?;
                let textbox = jvm
                    .new_class(
                        "org/kwis/msp/lwc/TextBoxComponent",
                        "(Ljava/lang/String;II)V",
                        (ClassInstanceRef::<String>::from(None), 0, 30),
                    )
                    .await?;
                let _: () = jvm.invoke_virtual(&field, text_class, "setMaxLength", "(I)V", (3,)).await?;
                for child in [&field, &textbox] {
                    let _: i32 = jvm
                        .invoke_virtual(&form, form_class, "addComponent", "(Lorg/kwis/msp/lwc/Component;)I", (child.clone(),))
                        .await?;
                }
                let outer = jvm.new_class(form_class, "()V", ()).await?;
                let _: i32 = jvm
                    .invoke_virtual(&outer, form_class, "addComponent", "(Lorg/kwis/msp/lwc/Component;)I", (form.clone(),))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &shell,
                        shell_class,
                        "setWorkComponent",
                        "(Lorg/kwis/msp/lwc/Component;)V",
                        (outer.clone(),),
                    )
                    .await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "show", "()V", ()).await?;
                let title = JavaLangString::from_rust_string(&jvm, "Title").await?;
                let _: () = jvm
                    .invoke_virtual(&shell, shell_class, "setTitle", "(Ljava/lang/String;)V", (title,))
                    .await?;
                let label: ClassInstanceRef<Component> = jvm
                    .invoke_virtual(&shell, shell_class, "getTitle", "()Lorg/kwis/msp/lwc/Component;", ())
                    .await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "serviceRepaints", "()V", ()).await?;
                let label_height: i32 = jvm.invoke_virtual(&label, shell_class, "getHeight", "()I", ()).await?;
                assert!(label_height > 0);
                assert_eq!(jvm.get_field::<i32>(&outer, "org/kwis/msp/lwc/Component", "y", "I").await?, label_height);
                let title_component = jvm.instantiate_class("test/TestShell").await?;
                let _: () = jvm
                    .invoke_special(&title_component, shell_class, "<init>", "(IIII)V", (0, 0, 10, 10))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &shell,
                        shell_class,
                        "setTitle",
                        "(Lorg/kwis/msp/lwc/Component;)V",
                        (title_component.clone(),),
                    )
                    .await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "serviceRepaints", "()V", ()).await?;
                assert!(jvm.get_field::<i32>(&title_component, "test/TestShell", "paintCount", "I").await? > 0);
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&shell, shell_class, "getIndexOf", "(Lorg/kwis/msp/lwc/Component;)I", (label,))
                        .await?,
                    -1
                );
                let _: () = jvm
                    .invoke_virtual(&shell, shell_class, "setTitle", "(Ljava/lang/String;)V", (None,))
                    .await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "serviceRepaints", "()V", ()).await?;
                assert_eq!(jvm.get_field::<i32>(&outer, "org/kwis/msp/lwc/Component", "y", "I").await?, 0);
                assert!(jvm.invoke_virtual::<_, i32>(&form, form_class, "getHeight", "()I", ()).await? > 0);
                for (method, key, widget, expected) in [
                    ("keyPressed", MIDPKeyCode::FIRE, &field, "A"),
                    ("keyRepeated", MIDPKeyCode::KEY_NUM1, &field, "A"),
                    ("keyPressed", MIDPKeyCode::KEY_NUM1, &field, "A가나"),
                    ("keyPressed", MIDPKeyCode::CLEAR, &field, "A가"),
                    ("keyPressed", MIDPKeyCode::DOWN, &textbox, ""),
                    ("keyPressed", MIDPKeyCode::KEY_STAR, &textbox, "가나다"),
                ] {
                    let _: () = jvm.invoke_virtual(&canvas, "net/wie/CardCanvas", method, "(I)V", (key as i32,)).await?;
                    let value: ClassInstanceRef<String> = jvm.invoke_virtual(widget, text_class, "getString", "()Ljava/lang/String;", ()).await?;
                    assert_eq!(JavaLangString::to_rust_string(&jvm, &value).await?, expected);
                }
                let _: () = jvm
                    .invoke_virtual(
                        &form,
                        form_class,
                        "addComponent",
                        "(ILorg/kwis/msp/lwc/Component;)V",
                        (1, tracked_child.clone()),
                    )
                    .await?;
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&form, form_class, "getIndexOf", "(Lorg/kwis/msp/lwc/Component;)I", (textbox.clone(),))
                        .await?,
                    2
                );
                let _: () = jvm.invoke_virtual(&shell, shell_class, "hide", "()V", ()).await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "show", "()V", ()).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &form,
                        form_class,
                        "removeComponent",
                        "(Lorg/kwis/msp/lwc/Component;)V",
                        (tracked_child.clone(),),
                    )
                    .await?;
                assert_eq!(
                    (
                        jvm.get_field::<i32>(&tracked_child, "test/TestShell", "showCount", "I").await?,
                        jvm.get_field::<i32>(&tracked_child, "test/TestShell", "hideCount", "I").await?
                    ),
                    (3, 3)
                );
                let _: () = jvm
                    .invoke_virtual(
                        &form,
                        form_class,
                        "setComponent",
                        "(ILorg/kwis/msp/lwc/Component;)V",
                        (0, tracked_child.clone()),
                    )
                    .await?;
                let first: ClassInstanceRef<Component> = jvm
                    .invoke_virtual(&form, form_class, "getComponent", "(I)Lorg/kwis/msp/lwc/Component;", (0,))
                    .await?;
                assert!(first.equals(&*tracked_child)?);
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&form, form_class, "getNumberOfComponent", "()I", ()).await?,
                    2
                );
                let height: i32 = jvm.invoke_virtual(&form, form_class, "getHeight", "()I", ()).await?;
                let _: () = jvm
                    .invoke_virtual(&tracked_child, shell_class, "configure", "(IIIII)V", (0, height, 10, 10, 3))
                    .await?;
                let before: i32 = jvm.invoke_virtual(&tracked_child, shell_class, "getYOnScreen", "()I", ()).await?;
                assert!(jvm.invoke_virtual::<_, bool>(&form, form_class, "scrollTo", "(II)Z", (0, 7)).await?);
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&tracked_child, shell_class, "getYOnScreen", "()I", ())
                        .await?,
                    before - 7
                );
                let _: () = jvm.invoke_virtual(&form, form_class, "removeAllComponents", "()V", ()).await?;
                let first: ClassInstanceRef<Component> = jvm
                    .invoke_virtual(&form, form_class, "getComponent", "(I)Lorg/kwis/msp/lwc/Component;", (0,))
                    .await?;
                assert!(first.is_null());
                let progress_class = "org/kwis/msp/lwc/ProgressComponent";
                let progress = jvm.new_class(progress_class, "(ZI)V", (true, 10)).await?;
                assert_eq!(jvm.invoke_virtual::<_, i32>(&progress, progress_class, "getStep", "()I", ()).await?, 1);
                for (method, arg) in [("setStep", 0), ("setStep", 11), ("setMaxValue", 0)] {
                    let result: JvmResult<()> = jvm.invoke_virtual(&progress, progress_class, method, "(I)V", (arg,)).await;
                    let Err(JavaError::JavaException(exception)) = result else {
                        panic!("expected IllegalArgumentException")
                    };
                    assert!(jvm.is_instance(&*exception, "java/lang/IllegalArgumentException"));
                }
                let _: i32 = jvm.invoke_virtual(&progress, progress_class, "setValue", "(I)I", (9,)).await?;
                let _: () = jvm.invoke_virtual(&progress, progress_class, "setStep", "(I)V", (4,)).await?;
                assert_eq!(jvm.invoke_virtual::<_, i32>(&progress, progress_class, "getValue", "()I", ()).await?, 8);
                let _: () = jvm.invoke_virtual(&progress, progress_class, "setMaxValue", "(I)V", (6,)).await?;
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&progress, progress_class, "getMaxValue", "()I", ()).await?,
                    6
                );
                assert_eq!(jvm.invoke_virtual::<_, i32>(&progress, progress_class, "getValue", "()I", ()).await?, 6);
                for (input, expected) in [(7, 6), (-1, 0), (5, 4)] {
                    assert_eq!(
                        jvm.invoke_virtual::<_, i32>(&progress, progress_class, "setValue", "(I)I", (input,))
                            .await?,
                        expected
                    );
                }

                let image: ClassInstanceRef<Image> = jvm
                    .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (6, 3))
                    .await?;
                let graphics_class = "org/kwis/msp/lcdui/Graphics";
                let graphics: ClassInstanceRef<Graphics> = jvm
                    .invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getGraphics", "()Lorg/kwis/msp/lcdui/Graphics;", ())
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&progress, progress_class, "configure", "(IIIII)V", (0, 0, 6, 3, 3))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&progress, progress_class, "setBackground", "(I)V", (0xffffff,))
                    .await?;
                let _: () = jvm.invoke_virtual(&progress, progress_class, "setMargin", "(II)V", (1, 1)).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &progress,
                        progress_class,
                        "paintContent",
                        "(Lorg/kwis/msp/lcdui/Graphics;)V",
                        (graphics.clone(),),
                    )
                    .await?;
                for (x, y, color) in [(3, 0, 0xffffff), (3, 1, 0), (4, 1, 0xcccccc), (3, 2, 0xffffff)] {
                    assert_eq!(
                        jvm.invoke_virtual::<_, i32>(&graphics, graphics_class, "getPixel", "(II)I", (x, y))
                            .await?,
                        color
                    );
                }

                let dialog_class = "org/kwis/msp/lwc/DialogComponent";
                let name = jvm
                    .new_class("org/kwis/msp/lwc/TextFieldComponent", "(Ljava/lang/String;I)V", (None, 0))
                    .await?;
                let dialog = jvm
                    .new_class(
                        dialog_class,
                        "(Lorg/kwis/msp/lwc/Component;Ljava/lang/String;I)V",
                        (name.clone(), None, 2),
                    )
                    .await?;
                system.event_queue().push(Event::Keydown(KeyCode::NUM1));
                for (button, result) in [(KeyCode::LEFT_SOFT_KEY, 11), (KeyCode::RIGHT_SOFT_KEY, 12)] {
                    system.event_queue().push(Event::Keydown(button));
                    assert_eq!(jvm.invoke_virtual::<_, i32>(&dialog, dialog_class, "doModal", "()I", ()).await?, result);
                    assert!(!jvm.invoke_virtual::<_, bool>(&dialog, dialog_class, "isShown", "()Z", ()).await?);
                }
                let value: ClassInstanceRef<String> = jvm.invoke_virtual(&name, text_class, "getString", "()Ljava/lang/String;", ()).await?;
                assert_eq!(JavaLangString::to_rust_string(&jvm, &value).await?, "가나다");
                let notice = jvm.new_class(dialog_class, "(I)V", (0,)).await?;
                let _: () = jvm.invoke_virtual(&notice, dialog_class, "setTimeout", "(I)V", (160,)).await?;
                assert_eq!(jvm.invoke_virtual::<_, i32>(&notice, dialog_class, "doModal", "()I", ()).await?, 10);

                let _: () = jvm.invoke_virtual(&shell, shell_class, "hide", "()V", ()).await?;
                let button_class = "org/kwis/msp/lwc/ButtonComponent";
                let label = JavaLangString::from_rust_string(&jvm, "OK").await?;
                let button = jvm
                    .new_class(button_class, "(Ljava/lang/String;Lorg/kwis/msp/lcdui/Image;)V", (label, None))
                    .await?;
                let listener = jvm.instantiate_class("test/TestAction").await?;
                let tag = jvm.new_class("java/lang/Object", "()V", ()).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &button,
                        button_class,
                        "setActionListener",
                        "(Lorg/kwis/msp/lwc/ActionListener;Ljava/lang/Object;)V",
                        (listener.clone(), tag.clone()),
                    )
                    .await?;
                let _: i32 = jvm
                    .invoke_virtual(&form, form_class, "addComponent", "(Lorg/kwis/msp/lwc/Component;)I", (field,))
                    .await?;
                let _: i32 = jvm
                    .invoke_virtual(&form, form_class, "addComponent", "(Lorg/kwis/msp/lwc/Component;)I", (button.clone(),))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&form, form_class, "setFocus", "(Lorg/kwis/msp/lwc/Component;)V", (button.clone(),))
                    .await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "show", "()V", ()).await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "serviceRepaints", "()V", ()).await?;
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&button, button_class, "getHeight", "()I", ()).await?,
                    jvm.invoke_virtual::<_, i32>(&button, button_class, "getPreferredHeight", "()I", ())
                        .await?
                );
                for method in ["keyPressed", "keyReleased"] {
                    let _: () = jvm
                        .invoke_virtual(&canvas, "net/wie/CardCanvas", method, "(I)V", (MIDPKeyCode::FIRE as i32,))
                        .await?;
                }
                let source: ClassInstanceRef<Component> = jvm
                    .get_field(&listener, "test/TestAction", "component", "Lorg/kwis/msp/lwc/Component;")
                    .await?;
                let object: ClassInstanceRef<Object> = jvm.get_field(&listener, "test/TestAction", "object", "Ljava/lang/Object;").await?;
                assert!(source.equals(&*button)? && object.equals(&*tag)?);

                let cmd = jvm.new_class(button_class, "()V", ()).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &cmd,
                        button_class,
                        "setActionListener",
                        "(Lorg/kwis/msp/lwc/ActionListener;Ljava/lang/Object;)V",
                        (listener.clone(), tag),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&shell, shell_class, "setCommand", "(Lorg/kwis/msp/lwc/Component;Z)V", (cmd.clone(), true))
                    .await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "serviceRepaints", "()V", ()).await?;
                let cmd_y: i32 = jvm.invoke_virtual(&cmd, button_class, "getY", "()I", ()).await?;
                let cmd_h: i32 = jvm.invoke_virtual(&cmd, button_class, "getHeight", "()I", ()).await?;
                assert!(cmd_h > 0);
                assert_eq!(jvm.invoke_virtual::<_, i32>(&outer, form_class, "getHeight", "()I", ()).await?, cmd_y);
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&shell, shell_class, "getHeight", "()I", ()).await?,
                    cmd_y + cmd_h
                );
                for method in ["keyPressed", "keyReleased"] {
                    let _: () = jvm
                        .invoke_virtual(&canvas, "net/wie/CardCanvas", method, "(I)V", (MIDPKeyCode::FIRE as i32,))
                        .await?;
                }
                let source: ClassInstanceRef<Component> = jvm
                    .get_field(&listener, "test/TestAction", "component", "Lorg/kwis/msp/lwc/Component;")
                    .await?;
                assert!(source.equals(&*cmd)?);
                let _: () = jvm
                    .invoke_virtual(&shell, shell_class, "setCommand", "(Lorg/kwis/msp/lwc/Component;Z)V", (None, false))
                    .await?;

                let shell_class = "com/ktf/kfc/GForm";
                let shell = jvm.new_class(shell_class, "(IIII)V", (0, 0, 140, 140)).await?;
                let form_class = "com/ktf/kfc/GFormComponent";
                let choice_class = "com/ktf/kfc/ChoiceText";
                let form = jvm.new_class(form_class, "()V", ()).await?;
                let mut strings = jvm.instantiate_array("Ljava/lang/String;", 2).await?;
                let first = JavaLangString::from_rust_string(&jvm, "I").await?;
                let second = JavaLangString::from_rust_string(&jvm, "MMMM").await?;
                jvm.store_array(&mut strings, 0, [first, second]).await?;
                let choice = jvm.new_class(choice_class, "([Ljava/lang/String;)V", (strings,)).await?;
                let _: i32 = jvm
                    .invoke_virtual(
                        &form,
                        form_class,
                        "addComponent",
                        "(Lorg/kwis/msp/lwc/Component;IIII)I",
                        (choice.clone(), 10, 25, 100, 24),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&shell, shell_class, "setWorkComponent", "(Lorg/kwis/msp/lwc/Component;)V", (form,))
                    .await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "show", "()V", ()).await?;
                let _: () = jvm.invoke_virtual(&shell, shell_class, "serviceRepaints", "()V", ()).await?;
                for (method, expected) in [("getX", 10), ("getY", 25), ("getWidth", 100), ("getHeight", 24)] {
                    assert_eq!(jvm.invoke_virtual::<_, i32>(&choice, choice_class, method, "()I", ()).await?, expected);
                }

                let screen: ClassInstanceRef<MidpImage> = jvm
                    .get_static_field("javax/microedition/lcdui/Display", "screenImage", "Ljavax/microedition/lcdui/Image;")
                    .await?;
                let pixels = jvm.instantiate_array("I", 80 * 20).await?;
                let mut previous = None;
                for (key, expected) in [(MIDPKeyCode::RIGHT, 1), (MIDPKeyCode::LEFT, 0)] {
                    let key = key as i32;
                    for method in ["keyPressed", "keyReleased"] {
                        let _: () = jvm.invoke_virtual(&canvas, "net/wie/CardCanvas", method, "(I)V", (key,)).await?;
                    }
                    assert_eq!(
                        jvm.invoke_virtual::<_, i32>(&choice, choice_class, "getSelectedIndex", "()I", ()).await?,
                        expected
                    );
                    let _: () = jvm.invoke_virtual(&shell, shell_class, "serviceRepaints", "()V", ()).await?;
                    let _: () = jvm
                        .invoke_virtual(
                            &screen,
                            "javax/microedition/lcdui/Image",
                            "getRGB",
                            "([IIIIIII)V",
                            (pixels.clone(), 0, 80, 20, 27, 80, 20),
                        )
                        .await?;
                    let rendered = jvm.load_array::<i32>(&pixels, 0, 80 * 20).await?;
                    if let Some(previous) = &previous {
                        assert!(&rendered != previous, "changing the selection must redraw the text between the arrows");
                    }
                    previous = Some(rendered);
                }

                let menu_class = "com/ktf/kfc/GMenubarForm";
                let menu = jvm.new_class(menu_class, "()V", ()).await?;
                let _: () = jvm.invoke_virtual(&menu, menu_class, "setIMEButtonPos", "(I)V", (0,)).await?;
                let field_class = "com/ktf/kfc/GTextField";
                let field = jvm
                    .new_class(field_class, "(Lcom/ktf/kfc/GMenubarForm;Ljava/lang/String;I)V", (menu.clone(), None, 0))
                    .await?;
                let listener: ClassInstanceRef<GTextListener> = jvm
                    .invoke_virtual(&field, field_class, "getGTextListener", "()Lcom/ktf/kfc/GTextListener;", ())
                    .await?;
                let mut order = jvm.instantiate_array("I", 2).await?;
                jvm.store_array(&mut order, 0, [3, 0]).await?;
                let _: () = jvm
                    .invoke_virtual(&listener, "com/ktf/kfc/GTextListener", "setIMEModes", "([I)V", (order,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&menu, menu_class, "setWorkComponent", "(Lorg/kwis/msp/lwc/Component;)V", (field.clone(),))
                    .await?;
                let _: () = jvm.invoke_virtual(&menu, menu_class, "show", "()V", ()).await?;
                let bar: ClassInstanceRef<GMenuBar> = jvm
                    .invoke_virtual(&menu, menu_class, "getGMenuBar", "()Lcom/ktf/kfc/GMenuBar;", ())
                    .await?;
                for (key, label) in [(MIDPKeyCode::KEY_NUM1, "한글"), (MIDPKeyCode::LEFT_SOFT_KEY, "영소")] {
                    let key = key as i32;
                    for method in ["keyPressed", "keyReleased"] {
                        let _: () = jvm.invoke_virtual(&canvas, "net/wie/CardCanvas", method, "(I)V", (key,)).await?;
                    }
                    let command: ClassInstanceRef<Command> = jvm
                        .invoke_virtual(&bar, "com/ktf/kfc/GMenuBar", "itemAt", "(I)Lorg/kwis/msp/lwc/Command;", (0,))
                        .await?;
                    let value: ClassInstanceRef<String> = jvm
                        .invoke_virtual(&command, "org/kwis/msp/lwc/Command", "getString", "()Ljava/lang/String;", ())
                        .await?;
                    assert_eq!(JavaLangString::to_rust_string(&jvm, &value).await?, label);
                }
                let text: ClassInstanceRef<String> = jvm.invoke_virtual(&field, field_class, "getString", "()Ljava/lang/String;", ()).await?;
                assert_eq!(JavaLangString::to_rust_string(&jvm, &text).await?, "가나다");

                // A shown opaque annunciator moves the card area below it: cards keep their own bounds, and cards without explicit bounds fill the smaller area.
                let shell_class = "org/kwis/msp/lwc/ShellComponent";
                let annunciator_class = "org/kwis/msp/lwc/AnnunciatorComponent";
                let display_height: i32 = jvm.invoke_virtual(&display, "org/kwis/msp/lcdui/Display", "getHeight", "()I", ()).await?;
                let transparent_annunciator = jvm.new_class(annunciator_class, "(Z)V", (true,)).await?;
                let _: () = jvm.invoke_virtual(&transparent_annunciator, annunciator_class, "show", "()V", ()).await?;
                let annunciator = jvm.new_class(annunciator_class, "(Z)V", (false,)).await?;
                let annunciator_height: i32 = jvm
                    .invoke_virtual(&annunciator, "org/kwis/msp/lwc/Component", "getHeight", "()I", ())
                    .await?;
                assert!(annunciator_height > 0);
                let proxy_class = "org/kwis/msp/lwc/ProxyCard";
                let created_before_show = jvm
                    .new_class(proxy_class, "(Lorg/kwis/msp/lwc/ContainerComponent;)V", (tracked_child.clone(),))
                    .await?;
                let _: () = jvm.invoke_virtual(&annunciator, annunciator_class, "show", "()V", ()).await?;
                let created_after_show = jvm
                    .new_class(proxy_class, "(Lorg/kwis/msp/lwc/ContainerComponent;)V", (tracked_child.clone(),))
                    .await?;
                let explicit = jvm
                    .new_class(
                        proxy_class,
                        "(Lorg/kwis/msp/lwc/ContainerComponent;IIII)V",
                        (tracked_child.clone(), 1, 2, 30, 400),
                    )
                    .await?;
                let default_shell = jvm.new_class(shell_class, "()V", ()).await?;
                for (target, class, expected) in [
                    (&created_before_show, "org/kwis/msp/lcdui/Card", (0, display_height)),
                    (&created_after_show, "org/kwis/msp/lcdui/Card", (0, display_height - annunciator_height)),
                    (&explicit, "org/kwis/msp/lcdui/Card", (2, 400)),
                    (&default_shell, "org/kwis/msp/lwc/Component", (0, display_height - annunciator_height)),
                ] {
                    let y: i32 = jvm.invoke_virtual(target, class, "getY", "()I", ()).await?;
                    let height: i32 = jvm.invoke_virtual(target, class, "getHeight", "()I", ()).await?;
                    assert_eq!((y, height), expected);
                }
                let docked: ClassInstanceRef<Card> = jvm
                    .invoke_virtual(&display, "org/kwis/msp/lcdui/Display", "getDockedCard", "()Lorg/kwis/msp/lcdui/Card;", ())
                    .await?;
                let annunciator_card: ClassInstanceRef<Card> = jvm
                    .invoke_virtual(&annunciator, shell_class, "getCard", "()Lorg/kwis/msp/lcdui/Card;", ())
                    .await?;
                assert!(docked.equals(&**annunciator_card)?);
                let result: JvmResult<()> = jvm.invoke_virtual(&annunciator, annunciator_class, "hide", "()V", ()).await;
                let Err(JavaError::JavaException(exception)) = result else {
                    panic!("expected IllegalStateException")
                };
                assert!(jvm.is_instance(&*exception, "java/lang/IllegalStateException"));
                Ok(())
            },
        )
    }
}
