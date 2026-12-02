use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lcdui::{Font, Graphics, Image};

const INSET: i32 = 2;

// class org.kwis.msp.lwc.LabelComponent
#[java_class(name = "org/kwis/msp/lwc/LabelComponent", extends = "org/kwis/msp/lwc/Component", public)]
pub struct LabelComponent {
    #[field(protected)]
    m_ft: ClassInstanceRef<Font>,
    #[field(protected)]
    m_str: ClassInstanceRef<String>,
    #[field(protected)]
    m_image: ClassInstanceRef<Image>,
}

#[java_methods]
impl LabelComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::<init>({this:?})");

        jvm.invoke_special(&this, "org/kwis/msp/lwc/LabelComponent", "<init>", "(Ljava/lang/String;)V", (None,))
            .await
    }

    #[method(constructor, public)]
    async fn init_with_label(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, label: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::<init>({this:?}, {label:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;
        let font: ClassInstanceRef<Font> = jvm
            .invoke_static("org/kwis/msp/lcdui/Font", "getDefaultFont", "()Lorg/kwis/msp/lcdui/Font;", ())
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/LabelComponent", "m_ft", "Lorg/kwis/msp/lcdui/Font;", font)
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/LabelComponent", "m_str", "Ljava/lang/String;", label)
            .await
    }

    #[method(constructor, public)]
    async fn init_with_image(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        image: ClassInstanceRef<Image>,
    ) -> JvmResult<()> {
        tracing::warn!("stub org.kwis.msp.lwc.LabelComponent::<init>({this:?}, {label:?}, {image:?})");

        jvm.invoke_special(&this, "org/kwis/msp/lwc/LabelComponent", "<init>", "(Ljava/lang/String;)V", (label,))
            .await
    }

    #[method(constructor, public)]
    async fn init_with_image_resource(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        resource: ClassInstanceRef<String>,
    ) -> JvmResult<()> {
        tracing::warn!("stub org.kwis.msp.lwc.LabelComponent::<init>({this:?}, {label:?}, {resource:?})");

        jvm.invoke_special(&this, "org/kwis/msp/lwc/LabelComponent", "<init>", "(Ljava/lang/String;)V", (label,))
            .await
    }

    #[method(public)]
    async fn set_label(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, label: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::setLabel({this:?}, {label:?})");
        jvm.put_field(&mut this, "org/kwis/msp/lwc/LabelComponent", "m_str", "Ljava/lang/String;", label)
            .await?;
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "invalidate", "()V", ()).await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn set_image(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::setImage({this:?}, {image:?})");
        jvm.put_field(
            &mut this,
            "org/kwis/msp/lwc/LabelComponent",
            "m_image",
            "Lorg/kwis/msp/lcdui/Image;",
            image,
        )
        .await?;
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "invalidate", "()V", ()).await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(protected)]
    async fn calc_preferred_size(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, width: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::calcPreferredSize({this:?}, {width})");
        let font: ClassInstanceRef<Font> = jvm
            .get_field(&this, "org/kwis/msp/lwc/LabelComponent", "m_ft", "Lorg/kwis/msp/lcdui/Font;")
            .await?;
        let label: ClassInstanceRef<String> = jvm
            .get_field(&this, "org/kwis/msp/lwc/LabelComponent", "m_str", "Ljava/lang/String;")
            .await?;
        let label_width: i32 = if label.is_null() {
            0
        } else {
            jvm.invoke_virtual(&font, "org/kwis/msp/lcdui/Font", "stringWidth", "(Ljava/lang/String;)I", (label,))
                .await?
        };
        let font_height: i32 = jvm.invoke_virtual(&font, "org/kwis/msp/lcdui/Font", "getHeight", "()I", ()).await?;
        let image: ClassInstanceRef<Image> = jvm
            .get_field(&this, "org/kwis/msp/lwc/LabelComponent", "m_image", "Lorg/kwis/msp/lcdui/Image;")
            .await?;
        let (image_width, image_height): (i32, i32) = if image.is_null() {
            (0, 0)
        } else {
            (
                jvm.invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getWidth", "()I", ()).await?,
                jvm.invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getHeight", "()I", ()).await?,
            )
        };
        let gap = if image_width > 0 && label_width > 0 { INSET } else { 0 };
        jvm.put_field(
            &mut this,
            "org/kwis/msp/lwc/Component",
            "prefW",
            "I",
            label_width + gap + image_width + 2 * INSET,
        )
        .await?;
        jvm.put_field(
            &mut this,
            "org/kwis/msp/lwc/Component",
            "prefH",
            "I",
            font_height.max(image_height) + 2 * INSET,
        )
        .await
    }

    #[method(public)]
    async fn paint_content(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::paintContent({this:?}, {g:?})");
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/Component",
                "paintContent",
                "(Lorg/kwis/msp/lcdui/Graphics;)V",
                (g.clone(),),
            )
            .await?;
        let image: ClassInstanceRef<Image> = jvm
            .get_field(&this, "org/kwis/msp/lwc/LabelComponent", "m_image", "Lorg/kwis/msp/lcdui/Image;")
            .await?;
        let mut x = INSET;
        if !image.is_null() {
            let image_width: i32 = jvm.invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getWidth", "()I", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &g,
                    "org/kwis/msp/lcdui/Graphics",
                    "drawImage",
                    "(Lorg/kwis/msp/lcdui/Image;III)V",
                    (image, x, INSET, 4),
                )
                .await?;
            x += image_width + INSET;
        }
        let label: ClassInstanceRef<String> = jvm
            .get_field(&this, "org/kwis/msp/lwc/LabelComponent", "m_str", "Ljava/lang/String;")
            .await?;
        if label.is_null() {
            return Ok(());
        }
        let font: ClassInstanceRef<Font> = jvm
            .get_field(&this, "org/kwis/msp/lwc/LabelComponent", "m_ft", "Lorg/kwis/msp/lcdui/Font;")
            .await?;
        let color: i32 = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/Component", "getForeground", "()I", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (color,))
            .await?;
        let _: () = jvm
            .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "setFont", "(Lorg/kwis/msp/lcdui/Font;)V", (font,))
            .await?;
        jvm.invoke_virtual(
            &g,
            "org/kwis/msp/lcdui/Graphics",
            "drawString",
            "(Ljava/lang/String;III)V",
            (label, x, INSET, 4),
        )
        .await
    }
}
