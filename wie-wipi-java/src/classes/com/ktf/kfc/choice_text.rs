use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::net::wie::KeyboardEventType;

use crate::classes::{
    net::wie::WIPIKeyCode,
    org::kwis::msp::lcdui::{Font, Graphics},
};

const ARROW_WIDTH: i32 = 8;
const INSET: i32 = 2;

// class com.ktf.kfc.ChoiceText
#[java_class(name = "com/ktf/kfc/ChoiceText", extends = "org/kwis/msp/lwc/Component", public)]
pub struct ChoiceText {
    #[field(private)]
    item: ClassInstanceRef<Array<String>>,
    #[field(private)]
    s_index: i32,
}

#[java_methods]
impl ChoiceText {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, item: ClassInstanceRef<Array<String>>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.ChoiceText::<init>({this:?}, {item:?})");
        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;
        let mask: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "mask", "I").await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "mask", "I", mask | 4).await?;
        jvm.put_field(&mut this, "com/ktf/kfc/ChoiceText", "item", "[Ljava/lang/String;", item)
            .await
    }

    #[method(public)]
    async fn get_selected_index(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.ChoiceText::getSelectedIndex({this:?})");
        jvm.get_field(&this, "com/ktf/kfc/ChoiceText", "s_index", "I").await
    }

    #[method(public)]
    async fn key_notify(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, kind: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.ChoiceText::keyNotify({this:?}, {kind}, {key})");
        let delta = match WIPIKeyCode::from_raw(key) {
            Some(WIPIKeyCode::LEFT) => -1,
            Some(WIPIKeyCode::RIGHT) => 1,
            _ => return Ok(false),
        };
        if matches!(
            KeyboardEventType::from_raw(kind),
            Some(KeyboardEventType::KeyPressed | KeyboardEventType::KeyRepeated)
        ) {
            let item: ClassInstanceRef<Array<String>> = jvm.get_field(&this, "com/ktf/kfc/ChoiceText", "item", "[Ljava/lang/String;").await?;
            let count = jvm.array_length(&item).await? as i32;
            if count > 1 {
                let index: i32 = jvm.get_field(&this, "com/ktf/kfc/ChoiceText", "s_index", "I").await?;
                jvm.put_field(&mut this, "com/ktf/kfc/ChoiceText", "s_index", "I", (index + delta).rem_euclid(count))
                    .await?;
                let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await?;
            }
        }
        Ok(true)
    }

    #[method(protected)]
    async fn calc_preferred_size(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, width: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.ChoiceText::calcPreferredSize({this:?}, {width})");
        let font: ClassInstanceRef<Font> = jvm
            .invoke_static("org/kwis/msp/lcdui/Font", "getDefaultFont", "()Lorg/kwis/msp/lcdui/Font;", ())
            .await?;
        let height: i32 = jvm.invoke_virtual(&font, "org/kwis/msp/lcdui/Font", "getHeight", "()I", ()).await?;
        let item: ClassInstanceRef<Array<String>> = jvm.get_field(&this, "com/ktf/kfc/ChoiceText", "item", "[Ljava/lang/String;").await?;
        let count = jvm.array_length(&item).await?;
        let mut longest = 0;
        for label in jvm.load_array::<ClassInstanceRef<String>>(&item, 0, count).await? {
            if !label.is_null() {
                let length: i32 = jvm
                    .invoke_virtual(&font, "org/kwis/msp/lcdui/Font", "stringWidth", "(Ljava/lang/String;)I", (label,))
                    .await?;
                longest = longest.max(length);
            }
        }
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "prefW", "I", longest + 2 * (INSET + ARROW_WIDTH))
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "prefH", "I", height + 2 * INSET)
            .await
    }

    #[method(public)]
    async fn paint_content(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.ChoiceText::paintContent({this:?}, {g:?})");
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/Component",
                "paintContent",
                "(Lorg/kwis/msp/lcdui/Graphics;)V",
                (g.clone(),),
            )
            .await?;
        let w: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "w", "I").await?;
        let h: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "h", "I").await?;
        if w <= 0 || h <= 0 {
            return Ok(());
        }
        let color: i32 = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/Component", "getForeground", "()I", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (color,))
            .await?;
        if jvm
            .invoke_virtual::<_, bool>(&this, "org/kwis/msp/lwc/Component", "hasFocus", "()Z", ())
            .await?
        {
            let _: () = jvm
                .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "drawRect", "(IIII)V", (0, 0, w - 1, h - 1))
                .await?;
        }
        let middle = h / 2;
        for (tip, tail) in [(INSET, ARROW_WIDTH - INSET), (w - INSET - 1, w - ARROW_WIDTH + INSET - 1)] {
            for y in [middle - 3, middle + 3] {
                let _: () = jvm
                    .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "drawLine", "(IIII)V", (tip, middle, tail, y))
                    .await?;
            }
        }
        let item: ClassInstanceRef<Array<String>> = jvm.get_field(&this, "com/ktf/kfc/ChoiceText", "item", "[Ljava/lang/String;").await?;
        if jvm.array_length(&item).await? == 0 {
            return Ok(());
        }
        let index: i32 = jvm.get_field(&this, "com/ktf/kfc/ChoiceText", "s_index", "I").await?;
        let label: ClassInstanceRef<String> = jvm.load_array(&item, index as usize, 1).await?.remove(0);
        if label.is_null() {
            return Ok(());
        }
        let font: ClassInstanceRef<Font> = jvm
            .invoke_static("org/kwis/msp/lcdui/Font", "getDefaultFont", "()Lorg/kwis/msp/lcdui/Font;", ())
            .await?;
        let font_height: i32 = jvm.invoke_virtual(&font, "org/kwis/msp/lcdui/Font", "getHeight", "()I", ()).await?;
        let _: () = jvm
            .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "setFont", "(Lorg/kwis/msp/lcdui/Font;)V", (font,))
            .await?;
        jvm.invoke_virtual(
            &g,
            "org/kwis/msp/lcdui/Graphics",
            "drawString",
            "(Ljava/lang/String;III)V",
            (label, w / 2, (h - font_height) / 2, 1),
        )
        .await
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};
    use test_utils::run_jvm_test;
    use wie_midp::classes::{
        javax::microedition::{lcdui::Image, midlet::MIDlet},
        net::wie::MIDPKeyCode,
    };
    use wie_util::Result;

    use crate::{
        classes::{net::wie::CardCanvas, org::kwis::msp::lcdui::Display},
        get_protos,
    };

    #[java_class(name = "test/ChoiceJlet", extends = "org/kwis/msp/lcdui/Jlet", public)]
    struct ChoiceJlet;

    #[java_methods]
    impl ChoiceJlet {}

    #[test]
    fn positioned_choice_cycles_and_repaints_on_arrow_keys() -> Result<()> {
        run_jvm_test(
            Box::new([wie_midp::get_protos().into(), get_protos().into(), Box::new([ChoiceJlet::as_proto()])]),
            |jvm| async move {
                let wipi_midlet_class = JavaLangString::from_rust_string(&jvm, "net/wie/WIPIMIDlet").await?;
                let _midlet: ClassInstanceRef<MIDlet> = jvm
                    .invoke_static(
                        "net/wie/Launcher",
                        "createMIDlet",
                        "(Ljava/lang/String;)Ljavax/microedition/midlet/MIDlet;",
                        (wipi_midlet_class,),
                    )
                    .await?;
                let jlet = jvm.instantiate_class("test/ChoiceJlet").await?;
                let _: () = jvm.invoke_special(&jlet, "org/kwis/msp/lcdui/Jlet", "<init>", "()V", ()).await?;
                let display: ClassInstanceRef<Display> = jvm
                    .invoke_static("org/kwis/msp/lcdui/Display", "getDefaultDisplay", "()Lorg/kwis/msp/lcdui/Display;", ())
                    .await?;
                let canvas: ClassInstanceRef<CardCanvas> = jvm
                    .get_field(&display, "org/kwis/msp/lcdui/Display", "cardCanvas", "Lnet/wie/CardCanvas;")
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
                let _: () = jvm.invoke_virtual(&choice, choice_class, "setBackground", "(I)V", (0xffffff,)).await?;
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

                let screen: ClassInstanceRef<Image> = jvm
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

                Ok(())
            },
        )
    }
}
