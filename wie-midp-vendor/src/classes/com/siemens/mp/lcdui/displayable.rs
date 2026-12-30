use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Displayable as MidpDisplayable, Image};

// abstract class com.siemens.mp.lcdui.Displayable
#[java_class(
    name = "com/siemens/mp/lcdui/Displayable",
    extends = "javax/microedition/lcdui/Displayable",
    public,
    abstract
)]
pub struct Displayable;

#[java_methods]
impl Displayable {
    #[method(public, static)]
    async fn set_headline_icon(
        _: &Jvm,
        _: &mut WieJvmContext,
        screen: ClassInstanceRef<MidpDisplayable>,
        icon: ClassInstanceRef<Image>,
    ) -> JvmResult<()> {
        tracing::warn!("stub com.siemens.mp.lcdui.Displayable::setHeadlineIcon({screen:?}, {icon:?})");

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, JavaChar, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::run_jvm_test;
    use wie_midp::classes::javax::microedition::lcdui::Image;

    #[test]
    fn icon_calls_preserve_the_form_title() -> wie_util::Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let title = JavaLangString::from_rust_string(&jvm, "Settings").await?;
            let form = jvm.new_class("com/siemens/mp/lcdui/Form", "(Ljava/lang/String;)V", (title,)).await?;
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(II)Ljavax/microedition/lcdui/Image;",
                    (1, 1),
                )
                .await?;
            let _: () = jvm
                .invoke_static(
                    "com/siemens/mp/lcdui/Displayable",
                    "setHeadlineIcon",
                    "(Ljavax/microedition/lcdui/Displayable;Ljavax/microedition/lcdui/Image;)V",
                    (form.clone(), image),
                )
                .await?;
            let label: ClassInstanceRef<String> = jvm
                .invoke_virtual(&form, "javax/microedition/lcdui/Displayable", "getTitle", "()Ljava/lang/String;", ())
                .await?;
            assert_eq!(JavaLangString::to_rust_string(&jvm, &label).await?, "Settings");
            let icon: JavaChar = jvm
                .invoke_static("com/siemens/mp/resource/Resource", "getCenterKeyIcon", "(I)C", (1,))
                .await?;
            assert_eq!(icon, 0);
            Ok(())
        })
    }
}
