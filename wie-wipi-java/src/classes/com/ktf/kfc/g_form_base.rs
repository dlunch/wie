use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::{
    net::wie::WIPIKeyCode,
    org::kwis::msp::{
        lcdui::{Graphics, Image},
        lwc::LabelComponent,
    },
};

// class com.ktf.kfc.GFormBase
#[java_class(name = "com/ktf/kfc/GFormBase", extends = "com/ktf/kfc/GForm", public)]
pub struct GFormBase {
    #[field(private)]
    background_image: ClassInstanceRef<Image>,
    #[field(private)]
    imgX: i32,
    #[field(private)]
    imgY: i32,
    #[field(private)]
    _isFirstPaint: bool,
}

#[java_methods]
impl GFormBase {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::<init>({this:?})");
        jvm.invoke_special(&this, "com/ktf/kfc/GFormBase", "<init>", "(Ljava/lang/String;I)V", (None, 0))
            .await
    }

    #[method(constructor, public)]
    async fn init_with_title(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, title: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::<init>({this:?}, {title:?})");
        jvm.invoke_special(&this, "com/ktf/kfc/GFormBase", "<init>", "(Ljava/lang/String;I)V", (title, 0))
            .await
    }

    #[method(constructor, public)]
    async fn init_with_title_id(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        title: ClassInstanceRef<String>,
        id: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::<init>({this:?}, {title:?}, {id})");
        let _: () = jvm.invoke_special(&this, "com/ktf/kfc/GForm", "<init>", "(I)V", (id,)).await?;
        jvm.put_field(&this, "com/ktf/kfc/GFormBase", "_isFirstPaint", "Z", true).await?;
        let _: () = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/Component", "setBackground", "(I)V", (0xffffff,))
            .await?;
        if !title.is_null() {
            let _: () = jvm
                .invoke_virtual(&this, "org/kwis/msp/lwc/ShellComponent", "setTitle", "(Ljava/lang/String;)V", (title,))
                .await?;
        }
        Ok(())
    }

    #[method(public)]
    async fn set_title_data(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        text: ClassInstanceRef<String>,
        icon: ClassInstanceRef<Image>,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::setTitleData({this:?}, {text:?}, {icon:?})");
        let mut label: ClassInstanceRef<LabelComponent> = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/ShellComponent", "getTitle", "()Lorg/kwis/msp/lwc/Component;", ())
            .await?;
        if label.is_null() {
            label = jvm.new_class("org/kwis/msp/lwc/LabelComponent", "()V", ()).await?.into();
            let _: () = jvm
                .invoke_virtual(
                    &this,
                    "org/kwis/msp/lwc/ShellComponent",
                    "setTitle",
                    "(Lorg/kwis/msp/lwc/Component;)V",
                    (label.clone(),),
                )
                .await?;
        }
        let _: () = jvm
            .invoke_virtual(&label, "org/kwis/msp/lwc/LabelComponent", "setLabel", "(Ljava/lang/String;)V", (text,))
            .await?;
        jvm.invoke_virtual(
            &label,
            "org/kwis/msp/lwc/LabelComponent",
            "setImage",
            "(Lorg/kwis/msp/lcdui/Image;)V",
            (icon,),
        )
        .await
    }

    #[method(public)]
    async fn set_background_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::setBackgroundImage({this:?}, {image:?})");
        jvm.put_field(&this, "com/ktf/kfc/GFormBase", "background_image", "Lorg/kwis/msp/lcdui/Image;", image)
            .await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn get_background_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("com.ktf.kfc.GFormBase::getBackgroundImage({this:?})");
        jvm.get_field(&this, "com/ktf/kfc/GFormBase", "background_image", "Lorg/kwis/msp/lcdui/Image;")
            .await
    }

    #[method(public)]
    async fn set_back_image_pos(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::setBackImagePos({this:?}, {x}, {y})");
        jvm.put_field(&this, "com/ktf/kfc/GFormBase", "imgX", "I", x).await?;
        jvm.put_field(&this, "com/ktf/kfc/GFormBase", "imgY", "I", y).await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn get_back_img_x(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.GFormBase::getBackImgX({this:?})");
        jvm.get_field(&this, "com/ktf/kfc/GFormBase", "imgX", "I").await
    }

    #[method(public)]
    async fn get_back_img_y(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.GFormBase::getBackImgY({this:?})");
        jvm.get_field(&this, "com/ktf/kfc/GFormBase", "imgY", "I").await
    }

    #[method(public)]
    #[allow(clippy::too_many_arguments)]
    async fn popup_message(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        title: ClassInstanceRef<String>,
        message: ClassInstanceRef<String>,
        timeout: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::popupMessage({this:?}, {title:?}, {message:?}, {timeout}, {x}, {y}, {width}, {height})");
        let label = jvm
            .new_class("org/kwis/msp/lwc/LabelComponent", "(Ljava/lang/String;)V", (message,))
            .await?;
        let dialog = jvm
            .new_class(
                "org/kwis/msp/lwc/DialogComponent",
                "(Lorg/kwis/msp/lwc/Component;Ljava/lang/String;IIIII)V",
                (label, title, 0, x, y, width, height),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&dialog, "org/kwis/msp/lwc/DialogComponent", "setTimeout", "(I)V", (timeout,))
            .await?;
        let _: i32 = jvm
            .invoke_virtual(&dialog, "org/kwis/msp/lwc/DialogComponent", "doModal", "()I", ())
            .await?;
        Ok(())
    }

    #[method(public)]
    async fn paint_content(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::paintContent({this:?}, {g:?})");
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
            .get_field(&this, "com/ktf/kfc/GFormBase", "background_image", "Lorg/kwis/msp/lcdui/Image;")
            .await?;
        if image.is_null() {
            return Ok(());
        }
        let x: i32 = jvm.get_field(&this, "com/ktf/kfc/GFormBase", "imgX", "I").await?;
        let y: i32 = jvm.get_field(&this, "com/ktf/kfc/GFormBase", "imgY", "I").await?;
        jvm.invoke_virtual(
            &g,
            "org/kwis/msp/lcdui/Graphics",
            "drawImage",
            "(Lorg/kwis/msp/lcdui/Image;III)V",
            (image, x, y, 0),
        )
        .await
    }

    #[method(protected)]
    async fn paint(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::paint({this:?}, {g:?})");
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/ContainerComponent",
                "paint",
                "(Lorg/kwis/msp/lcdui/Graphics;)V",
                (g.clone(),),
            )
            .await?;
        if jvm.get_field::<bool>(&this, "com/ktf/kfc/GFormBase", "_isFirstPaint", "Z").await? {
            jvm.put_field(&this, "com/ktf/kfc/GFormBase", "_isFirstPaint", "Z", false).await?;
            let _: () = jvm
                .invoke_virtual(
                    &this,
                    "com/ktf/kfc/GFormBase",
                    "afterFirstPainted",
                    "(Lorg/kwis/msp/lcdui/Graphics;)V",
                    (g,),
                )
                .await?;
        }
        Ok(())
    }

    #[method(protected)]
    async fn after_first_painted(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::afterFirstPainted({this:?}, {g:?})");
        Ok(())
    }

    #[method(public)]
    async fn focus_notify(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, focus: bool) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::focusNotify({this:?}, {focus})");
        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/ContainerComponent", "focusNotify", "(Z)V", (focus,))
            .await?;
        let _: bool = jvm
            .invoke_virtual(&this, "com/ktf/kfc/GFormBase", "focusChanged", "(Z)Z", (focus,))
            .await?;
        Ok(())
    }

    #[method(protected)]
    async fn focus_changed(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, focus: bool) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GFormBase::focusChanged({this:?}, {focus})");
        Ok(false)
    }

    #[method(public)]
    async fn key_notify(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, kind: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GFormBase::keyNotify({this:?}, {kind}, {key})");
        if key == WIPIKeyCode::CLEAR as i32
            && jvm
                .invoke_virtual::<_, bool>(&this, "com/ktf/kfc/GFormBase", "onCancelKey", "(I)Z", (kind,))
                .await?
        {
            return Ok(true);
        }
        jvm.invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "keyNotify", "(II)Z", (kind, key))
            .await
    }

    #[method(protected)]
    async fn on_cancel_key(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, kind: i32) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GFormBase::onCancelKey({this:?}, {kind})");
        Ok(false)
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};
    use test_utils::run_jvm_test;
    use wie_midp::classes::javax::microedition::midlet::MIDlet;
    use wie_util::Result;

    use crate::classes::org::kwis::msp::{lcdui::Image, lwc::LabelComponent};
    use crate::get_protos;

    #[java_class(name = "test/TitleJlet", extends = "org/kwis/msp/lcdui/Jlet", public)]
    struct TitleJlet;

    #[java_methods]
    impl TitleJlet {}

    #[test]
    fn set_title_data_updates_the_existing_label_and_fits_its_icon() -> Result<()> {
        run_jvm_test(
            Box::new([wie_midp::get_protos().into(), get_protos().into(), Box::new([TitleJlet::as_proto()])]),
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
                let jlet = jvm.instantiate_class("test/TitleJlet").await?;
                let _: () = jvm.invoke_special(&jlet, "org/kwis/msp/lcdui/Jlet", "<init>", "()V", ()).await?;

                let form_class = "com/ktf/kfc/GFormBase";
                let form = jvm.new_class(form_class, "()V", ()).await?;
                let caption = JavaLangString::from_rust_string(&jvm, "Name").await?;
                let _: () = jvm
                    .invoke_virtual(
                        &form,
                        form_class,
                        "setTitleData",
                        "(Ljava/lang/String;Lorg/kwis/msp/lcdui/Image;)V",
                        (caption.clone(), None),
                    )
                    .await?;
                let title: ClassInstanceRef<LabelComponent> = jvm
                    .invoke_virtual(&form, form_class, "getTitle", "()Lorg/kwis/msp/lwc/Component;", ())
                    .await?;
                let icon: ClassInstanceRef<Image> = jvm
                    .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (4, 35))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &form,
                        form_class,
                        "setTitleData",
                        "(Ljava/lang/String;Lorg/kwis/msp/lcdui/Image;)V",
                        (caption, icon),
                    )
                    .await?;
                let updated: ClassInstanceRef<LabelComponent> = jvm
                    .invoke_virtual(&form, form_class, "getTitle", "()Lorg/kwis/msp/lwc/Component;", ())
                    .await?;
                assert!(title.equals(&**updated)?);
                let _: () = jvm.invoke_virtual(&form, form_class, "show", "()V", ()).await?;
                let _: () = jvm.invoke_virtual(&form, form_class, "serviceRepaints", "()V", ()).await?;
                assert!(
                    jvm.invoke_virtual::<_, i32>(&title, "org/kwis/msp/lwc/Component", "getHeight", "()I", ())
                        .await?
                        >= 35
                );

                Ok(())
            },
        )
    }
}
