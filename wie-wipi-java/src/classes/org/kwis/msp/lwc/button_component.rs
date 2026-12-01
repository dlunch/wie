use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::{Object, String};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::net::wie::KeyboardEventType;

use crate::classes::{
    net::wie::WIPIKeyCode,
    org::kwis::msp::{
        lcdui::{Font, Graphics, Image},
        lwc::ActionListener,
    },
};

const INSET: i32 = 2;

// class org.kwis.msp.lwc.ButtonComponent
#[java_class(name = "org/kwis/msp/lwc/ButtonComponent", extends = "org/kwis/msp/lwc/Component", public)]
pub struct ButtonComponent {
    #[field(private)]
    str: ClassInstanceRef<String>,
    #[field(private)]
    img: ClassInstanceRef<Image>,
    #[field(private)]
    l: ClassInstanceRef<ActionListener>,
    #[field(private)]
    o: ClassInstanceRef<Object>,
    #[field(private)]
    bPressed: bool,
    #[field(private)]
    ft: ClassInstanceRef<Font>,
}

#[java_methods]
impl ButtonComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::<init>({this:?})");
        jvm.invoke_special(
            &this,
            "org/kwis/msp/lwc/ButtonComponent",
            "<init>",
            "(Ljava/lang/String;Lorg/kwis/msp/lcdui/Image;)V",
            (None, None),
        )
        .await
    }

    #[method(constructor, public)]
    async fn init_with_label(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        image: ClassInstanceRef<Image>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::<init>({this:?}, {label:?}, {image:?})");
        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;
        // Buttons take input focus so that the select key reaches them.
        let mask: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "mask", "I").await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "mask", "I", mask | 4).await?;
        let font: ClassInstanceRef<Font> = jvm
            .invoke_static("org/kwis/msp/lcdui/Font", "getDefaultFont", "()Lorg/kwis/msp/lcdui/Font;", ())
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ButtonComponent", "ft", "Lorg/kwis/msp/lcdui/Font;", font)
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ButtonComponent", "str", "Ljava/lang/String;", label)
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ButtonComponent", "img", "Lorg/kwis/msp/lcdui/Image;", image)
            .await
    }

    #[method(public)]
    async fn set_font(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, font: ClassInstanceRef<Font>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::setFont({this:?}, {font:?})");
        let font = if font.is_null() {
            jvm.invoke_static("org/kwis/msp/lcdui/Font", "getDefaultFont", "()Lorg/kwis/msp/lcdui/Font;", ())
                .await?
        } else {
            font
        };
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ButtonComponent", "ft", "Lorg/kwis/msp/lcdui/Font;", font)
            .await?;
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "invalidate", "()V", ()).await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn get_font(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Font>> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::getFont({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "ft", "Lorg/kwis/msp/lcdui/Font;")
            .await
    }

    #[method(public)]
    async fn set_action_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<ActionListener>,
        object: ClassInstanceRef<Object>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::setActionListener({this:?}, {listener:?}, {object:?})");
        jvm.put_field(
            &mut this,
            "org/kwis/msp/lwc/ButtonComponent",
            "l",
            "Lorg/kwis/msp/lwc/ActionListener;",
            listener,
        )
        .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ButtonComponent", "o", "Ljava/lang/Object;", object)
            .await
    }

    #[method(public)]
    async fn key_notify(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, kind: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::keyNotify({this:?}, {kind}, {key})");
        if key != WIPIKeyCode::FIRE as i32 {
            return Ok(false);
        }
        let pressed: bool = jvm.get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "bPressed", "Z").await?;
        let release = match KeyboardEventType::from_raw(kind) {
            Some(KeyboardEventType::KeyPressed) => false,
            Some(KeyboardEventType::KeyReleased) if pressed => true,
            _ => return Ok(true),
        };
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ButtonComponent", "bPressed", "Z", !release)
            .await?;
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await?;
        if !release {
            return Ok(true);
        }
        let listener: ClassInstanceRef<ActionListener> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "l", "Lorg/kwis/msp/lwc/ActionListener;")
            .await?;
        if listener.is_null() {
            return Ok(true);
        }
        let object: ClassInstanceRef<Object> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "o", "Ljava/lang/Object;")
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &listener,
                "org/kwis/msp/lwc/ActionListener",
                "action",
                "(Lorg/kwis/msp/lwc/Component;Ljava/lang/Object;)V",
                (this, object),
            )
            .await?;
        Ok(true)
    }

    #[method(public)]
    async fn set_string(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, label: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::setString({this:?}, {label:?})");
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ButtonComponent", "str", "Ljava/lang/String;", label)
            .await?;
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "invalidate", "()V", ()).await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn get_string(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::getString({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "str", "Ljava/lang/String;")
            .await
    }

    #[method(public)]
    async fn get_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::getImage({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "img", "Lorg/kwis/msp/lcdui/Image;")
            .await
    }

    #[method(public)]
    async fn set_image(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::setImage({this:?}, {image:?})");
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ButtonComponent", "img", "Lorg/kwis/msp/lcdui/Image;", image)
            .await?;
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "invalidate", "()V", ()).await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    // Returns the image size, the label width and the font height; the image precedes the label on one row.
    async fn measure(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<((i32, i32), i32, i32)> {
        let image: ClassInstanceRef<Image> = jvm
            .get_field(this, "org/kwis/msp/lwc/ButtonComponent", "img", "Lorg/kwis/msp/lcdui/Image;")
            .await?;
        let image_size = if image.is_null() {
            (0, 0)
        } else {
            (
                jvm.invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getWidth", "()I", ()).await?,
                jvm.invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getHeight", "()I", ()).await?,
            )
        };
        let font: ClassInstanceRef<Font> = jvm
            .get_field(this, "org/kwis/msp/lwc/ButtonComponent", "ft", "Lorg/kwis/msp/lcdui/Font;")
            .await?;
        let label: ClassInstanceRef<String> = jvm
            .get_field(this, "org/kwis/msp/lwc/ButtonComponent", "str", "Ljava/lang/String;")
            .await?;
        let label_width: i32 = if label.is_null() {
            0
        } else {
            jvm.invoke_virtual(&font, "org/kwis/msp/lcdui/Font", "stringWidth", "(Ljava/lang/String;)I", (label,))
                .await?
        };
        let font_height: i32 = jvm.invoke_virtual(&font, "org/kwis/msp/lcdui/Font", "getHeight", "()I", ()).await?;
        Ok((image_size, label_width, font_height))
    }

    #[method(protected)]
    async fn calc_preferred_size(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, width: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::calcPreferredSize({this:?}, {width})");
        let ((image_w, image_h), label_w, font_h) = Self::measure(jvm, &this).await?;
        let gap = if image_w > 0 && label_w > 0 { INSET } else { 0 };
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "prefW", "I", image_w + gap + label_w + 2 * INSET)
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "prefH", "I", image_h.max(font_h) + 2 * INSET)
            .await
    }

    #[method(public)]
    async fn paint_content(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::paintContent({this:?}, {g:?})");
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/Component",
                "paintContent",
                "(Lorg/kwis/msp/lcdui/Graphics;)V",
                (g.clone(),),
            )
            .await?;
        let width: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "w", "I").await?;
        let height: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "h", "I").await?;
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let ((image_w, image_h), label_w, font_h) = Self::measure(jvm, &this).await?;
        let color: i32 = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/Component", "getForeground", "()I", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (color,))
            .await?;
        let _: () = jvm
            .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "drawRect", "(IIII)V", (0, 0, width - 1, height - 1))
            .await?;
        // Focus and a held select key thicken the frame; the specification leaves the button's look to the implementation.
        let focused: bool = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "hasFocus", "()Z", ()).await?;
        let pressed: bool = jvm.get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "bPressed", "Z").await?;
        if focused || pressed {
            let _: () = jvm
                .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "drawRect", "(IIII)V", (1, 1, width - 3, height - 3))
                .await?;
        }
        let gap = if image_w > 0 && label_w > 0 { INSET } else { 0 };
        let mut x = (width - image_w - gap - label_w) / 2;
        if image_w > 0 {
            let image: ClassInstanceRef<Image> = jvm
                .get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "img", "Lorg/kwis/msp/lcdui/Image;")
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &g,
                    "org/kwis/msp/lcdui/Graphics",
                    "drawImage",
                    "(Lorg/kwis/msp/lcdui/Image;III)V",
                    (image, x, (height - image_h) / 2, 4),
                )
                .await?;
            x += image_w + gap;
        }
        if label_w == 0 {
            return Ok(());
        }
        let font: ClassInstanceRef<Font> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "ft", "Lorg/kwis/msp/lcdui/Font;")
            .await?;
        let label: ClassInstanceRef<String> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ButtonComponent", "str", "Ljava/lang/String;")
            .await?;
        let _: () = jvm
            .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "setFont", "(Lorg/kwis/msp/lcdui/Font;)V", (font,))
            .await?;
        jvm.invoke_virtual(
            &g,
            "org/kwis/msp/lcdui/Graphics",
            "drawString",
            "(Ljava/lang/String;III)V",
            (label, x, (height - font_h) / 2, 4),
        )
        .await
    }
}
