use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::{Object, String};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::net::wie::KeyboardEventType;

use crate::classes::{
    net::wie::WIPIKeyCode,
    org::kwis::msp::{
        lcdui::{Font, Graphics},
        lwc::{Command, CommandListener},
    },
};

const SLOTS: [&str; 3] = ["cmdleft", "cmdcenter", "cmdright"];

// class com.ktf.kfc.GMenuBar
#[java_class(name = "com/ktf/kfc/GMenuBar", extends = "org/kwis/msp/lwc/CommandBarComponent", public)]
pub struct GMenuBar {
    #[field(public, static, final)]
    LEFT: i32,
    #[field(public, static, final)]
    CENTER: i32,
    #[field(public, static, final)]
    RIGHT: i32,
    #[field(public, static, final)]
    ICON_HEIGHT: i32,
    #[field]
    cmdleft: ClassInstanceRef<Command>,
    #[field]
    cmdcenter: ClassInstanceRef<Command>,
    #[field]
    cmdright: ClassInstanceRef<Command>,
    #[field]
    cl: ClassInstanceRef<CommandListener>,
    #[field]
    clObj: ClassInstanceRef<Object>,
}

#[java_methods]
impl GMenuBar {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenuBar::<clinit>()");
        jvm.put_static_field("com/ktf/kfc/GMenuBar", "LEFT", "I", 0).await?;
        jvm.put_static_field("com/ktf/kfc/GMenuBar", "CENTER", "I", 1).await?;
        jvm.put_static_field("com/ktf/kfc/GMenuBar", "RIGHT", "I", 2).await?;
        jvm.put_static_field("com/ktf/kfc/GMenuBar", "ICON_HEIGHT", "I", 13).await
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenuBar::<init>({this:?})");
        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/CommandBarComponent", "<init>", "()V", ())
            .await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "setBackground", "(I)V", (0xe0e0e0,))
            .await
    }

    #[method(public)]
    async fn set_command_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<CommandListener>,
        object: ClassInstanceRef<Object>,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenuBar::setCommandListener({this:?}, {listener:?}, {object:?})");
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/CommandBarComponent",
                "setCommandListener",
                "(Lorg/kwis/msp/lwc/CommandListener;Ljava/lang/Object;)V",
                (listener.clone(), object.clone()),
            )
            .await?;
        jvm.put_field(&mut this, "com/ktf/kfc/GMenuBar", "cl", "Lorg/kwis/msp/lwc/CommandListener;", listener)
            .await?;
        jvm.put_field(&mut this, "com/ktf/kfc/GMenuBar", "clObj", "Ljava/lang/Object;", object)
            .await
    }

    #[method(public)]
    async fn get_command_listener(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<CommandListener>> {
        tracing::debug!("com.ktf.kfc.GMenuBar::getCommandListener({this:?})");
        jvm.get_field(&this, "com/ktf/kfc/GMenuBar", "cl", "Lorg/kwis/msp/lwc/CommandListener;")
            .await
    }

    #[method(public, name = "setItem")]
    async fn set_item_label(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pos: i32,
        label: ClassInstanceRef<String>,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenuBar::setItem({this:?}, {pos}, {label:?})");
        let command: ClassInstanceRef<Command> = if label.is_null() {
            None.into()
        } else {
            jvm.new_class("org/kwis/msp/lwc/Command", "(Ljava/lang/String;Ljava/lang/Object;)V", (label, None))
                .await?
                .into()
        };
        jvm.invoke_virtual(&this, "com/ktf/kfc/GMenuBar", "setItem", "(ILorg/kwis/msp/lwc/Command;)V", (pos, command))
            .await
    }

    #[method(public)]
    async fn set_item(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        pos: i32,
        command: ClassInstanceRef<Command>,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenuBar::setItem({this:?}, {pos}, {command:?})");
        let Some(slot) = SLOTS.get(pos as usize) else { return Ok(()) };
        jvm.put_field(&mut this, "com/ktf/kfc/GMenuBar", slot, "Lorg/kwis/msp/lwc/Command;", command)
            .await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn item_at(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, pos: i32) -> JvmResult<ClassInstanceRef<Command>> {
        tracing::debug!("com.ktf.kfc.GMenuBar::itemAt({this:?}, {pos})");
        let Some(slot) = SLOTS.get(pos as usize) else { return Ok(None.into()) };
        jvm.get_field(&this, "com/ktf/kfc/GMenuBar", slot, "Lorg/kwis/msp/lwc/Command;").await
    }

    #[method(public, name = "getPreferredHeight")]
    async fn get_preferred_height_with_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.GMenuBar::getPreferredHeight({this:?}, {width})");
        jvm.invoke_virtual(&this, "com/ktf/kfc/GMenuBar", "getPreferredHeight", "()I", ()).await
    }

    #[method(public)]
    async fn get_preferred_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.GMenuBar::getPreferredHeight({this:?})");
        let font: ClassInstanceRef<Font> = jvm
            .invoke_static("org/kwis/msp/lcdui/Font", "getDefaultFont", "()Lorg/kwis/msp/lcdui/Font;", ())
            .await?;
        let h: i32 = jvm.invoke_virtual(&font, "org/kwis/msp/lcdui/Font", "getHeight", "()I", ()).await?;
        Ok(h.max(13) + 2)
    }

    #[method(public)]
    async fn paint_content(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenuBar::paintContent({this:?}, {g:?})");
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/Component",
                "paintContent",
                "(Lorg/kwis/msp/lcdui/Graphics;)V",
                (g.clone(),),
            )
            .await?;
        let width: i32 = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "getWidth", "()I", ()).await?;
        let color: i32 = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/Component", "getForeground", "()I", ())
            .await?;
        let font: ClassInstanceRef<Font> = jvm
            .invoke_static("org/kwis/msp/lcdui/Font", "getDefaultFont", "()Lorg/kwis/msp/lcdui/Font;", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (color,))
            .await?;
        let _: () = jvm
            .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "setFont", "(Lorg/kwis/msp/lcdui/Font;)V", (font,))
            .await?;
        for (pos, (x, anchor)) in [(2, 4), (width / 2, 1), (width - 2, 8)].into_iter().enumerate() {
            let command: ClassInstanceRef<Command> = jvm
                .invoke_virtual(&this, "com/ktf/kfc/GMenuBar", "itemAt", "(I)Lorg/kwis/msp/lwc/Command;", (pos as i32,))
                .await?;
            if command.is_null() {
                continue;
            }
            let label: ClassInstanceRef<String> = jvm
                .invoke_virtual(&command, "org/kwis/msp/lwc/Command", "getString", "()Ljava/lang/String;", ())
                .await?;
            if !label.is_null() {
                let _: () = jvm
                    .invoke_virtual(
                        &g,
                        "org/kwis/msp/lcdui/Graphics",
                        "drawString",
                        "(Ljava/lang/String;III)V",
                        (label, x, 1, anchor),
                    )
                    .await?;
            }
        }
        Ok(())
    }

    #[method(protected)]
    async fn key_notify(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, kind: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GMenuBar::keyNotify({this:?}, {kind}, {key})");
        let pos = match WIPIKeyCode::from_raw(key) {
            Some(WIPIKeyCode::LEFT_SOFT_KEY) => 0,
            Some(WIPIKeyCode::FIRE) => 1,
            Some(WIPIKeyCode::RIGHT_SOFT_KEY) => 2,
            _ => return Ok(false),
        };
        let command: ClassInstanceRef<Command> = jvm
            .invoke_virtual(&this, "com/ktf/kfc/GMenuBar", "itemAt", "(I)Lorg/kwis/msp/lwc/Command;", (pos,))
            .await?;
        let listener: ClassInstanceRef<CommandListener> = jvm
            .invoke_virtual(
                &this,
                "com/ktf/kfc/GMenuBar",
                "getCommandListener",
                "()Lorg/kwis/msp/lwc/CommandListener;",
                (),
            )
            .await?;
        if command.is_null() || listener.is_null() {
            return Ok(false);
        }
        if kind == KeyboardEventType::KeyPressed as i32 {
            let object: ClassInstanceRef<Object> = jvm.get_field(&this, "com/ktf/kfc/GMenuBar", "clObj", "Ljava/lang/Object;").await?;
            let select: i32 = jvm.get_static_field("org/kwis/msp/lwc/CommandListener", "SELECT", "I").await?;
            let _: () = jvm
                .invoke_virtual(
                    &listener,
                    "org/kwis/msp/lwc/CommandListener",
                    "commandAction",
                    "(Lorg/kwis/msp/lwc/Command;ILjava/lang/Object;)V",
                    (command, select, object),
                )
                .await?;
        }
        Ok(true)
    }
}
