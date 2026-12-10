use alloc::string::String as RustString;

use jvm::{Array, ClassInstanceRef, JavaChar, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_backend::canvas::string_width;
use wie_jvm_support::WieJvmContext;

const FACE_SYSTEM: i32 = 0;
const FACE_MONOSPACE: i32 = 32;
const FACE_PROPORTIONAL: i32 = 64;
const STYLE_PLAIN: i32 = 0;
const STYLE_BOLD: i32 = 1;
const STYLE_ITALIC: i32 = 2;
const STYLE_UNDERLINED: i32 = 4;
const SIZE_SMALL: i32 = 8;
const SIZE_MEDIUM: i32 = 0;
const SIZE_LARGE: i32 = 16;

// class javax.microedition.lcdui.Font
#[java_class(name = "javax/microedition/lcdui/Font", public, final)]
pub struct Font {
    #[field(public, static, final)]
    FACE_SYSTEM: i32,
    #[field(public, static, final)]
    FACE_MONOSPACE: i32,
    #[field(public, static, final)]
    FACE_PROPORTIONAL: i32,
    #[field(public, static, final)]
    STYLE_PLAIN: i32,
    #[field(public, static, final)]
    STYLE_BOLD: i32,
    #[field(public, static, final)]
    STYLE_ITALIC: i32,
    #[field(public, static, final)]
    STYLE_UNDERLINED: i32,
    #[field(public, static, final)]
    SIZE_SMALL: i32,
    #[field(public, static, final)]
    SIZE_MEDIUM: i32,
    #[field(public, static, final)]
    SIZE_LARGE: i32,
    #[field(private, final)]
    face: i32,
    #[field(private, final)]
    style: i32,
    #[field(private, final)]
    size: i32,
    #[field(private, static, final)]
    defaultFont: ClassInstanceRef<Self>,
}

#[java_methods]
impl Font {
    pub const HEIGHT: i32 = 12;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Font::<clinit>");

        jvm.put_static_field("javax/microedition/lcdui/Font", "FACE_SYSTEM", "I", FACE_SYSTEM)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "FACE_MONOSPACE", "I", FACE_MONOSPACE)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "FACE_PROPORTIONAL", "I", FACE_PROPORTIONAL)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "STYLE_PLAIN", "I", STYLE_PLAIN)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "STYLE_BOLD", "I", STYLE_BOLD)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "STYLE_ITALIC", "I", STYLE_ITALIC)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "STYLE_UNDERLINED", "I", STYLE_UNDERLINED)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "SIZE_MEDIUM", "I", SIZE_MEDIUM)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "SIZE_SMALL", "I", SIZE_SMALL)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "SIZE_LARGE", "I", SIZE_LARGE)
            .await?;
        jvm.put_static_field(
            "javax/microedition/lcdui/Font",
            "defaultFont",
            "Ljavax/microedition/lcdui/Font;",
            jvm.new_class("javax/microedition/lcdui/Font", "(III)V", (FACE_SYSTEM, STYLE_PLAIN, SIZE_MEDIUM))
                .await?,
        )
        .await?;

        Ok(())
    }

    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, face: i32, style: i32, size: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Font::<init>({this:?}, {face}, {style}, {size})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Font", "face", "I", face).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Font", "style", "I", style).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Font", "size", "I", size).await
    }

    #[method(public)]
    async fn get_height(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Font::getHeight({this:?})");

        Ok(Self::HEIGHT) // TODO: hardcoded
    }

    #[method(public)]
    async fn get_baseline_position(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Font::getBaselinePosition({this:?})");

        Ok(10)
    }

    #[method(public, static)]
    async fn get_default_font(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Self>> {
        tracing::debug!("javax.microedition.lcdui.Font::getDefaultFont()");

        jvm.get_static_field("javax/microedition/lcdui/Font", "defaultFont", "Ljavax/microedition/lcdui/Font;")
            .await
    }

    #[method(public, static)]
    async fn get_font(jvm: &Jvm, _: &mut WieJvmContext, face: i32, style: i32, size: i32) -> JvmResult<ClassInstanceRef<Font>> {
        tracing::debug!("javax.microedition.lcdui.Font::getFont({face}, {style}, {size})");

        if !matches!(face, FACE_SYSTEM | FACE_MONOSPACE | FACE_PROPORTIONAL)
            || style & !(STYLE_BOLD | STYLE_ITALIC | STYLE_UNDERLINED) != 0
            || !matches!(size, SIZE_SMALL | SIZE_MEDIUM | SIZE_LARGE)
        {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid font attributes").await);
        }

        Ok(jvm
            .new_class("javax/microedition/lcdui/Font", "(III)V", (face, style, size))
            .await?
            .into())
    }

    #[method(name = "getFont", public, static)]
    async fn get_font_by_specifier(jvm: &Jvm, _: &mut WieJvmContext, font_specifier: i32) -> JvmResult<ClassInstanceRef<Font>> {
        tracing::warn!("stub javax.microedition.lcdui.Font::getFont({font_specifier})");

        jvm.invoke_static("javax/microedition/lcdui/Font", "getDefaultFont", "()Ljavax/microedition/lcdui/Font;", ())
            .await
    }

    #[method(public)]
    async fn get_face(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::getFace({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/Font", "face", "I").await
    }

    #[method(public)]
    async fn get_style(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::getStyle({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/Font", "style", "I").await
    }

    #[method(public)]
    async fn get_size(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::getSize({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/Font", "size", "I").await
    }

    #[method(public)]
    async fn is_plain(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.lcdui.Font::isPlain({this:?})");

        let style: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "style", "I").await?;
        Ok(style == STYLE_PLAIN)
    }

    #[method(public)]
    async fn is_bold(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.lcdui.Font::isBold({this:?})");

        let style: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "style", "I").await?;
        Ok(style & STYLE_BOLD != 0)
    }

    #[method(public)]
    async fn is_italic(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.lcdui.Font::isItalic({this:?})");

        let style: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "style", "I").await?;
        Ok(style & STYLE_ITALIC != 0)
    }

    #[method(public)]
    async fn is_underlined(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.lcdui.Font::isUnderlined({this:?})");

        let style: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "style", "I").await?;
        Ok(style & STYLE_UNDERLINED != 0)
    }

    #[method(public)]
    async fn string_width(jvm: &Jvm, context: &mut WieJvmContext, _: ClassInstanceRef<Self>, string: ClassInstanceRef<String>) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Font::stringWidth({string:?})");

        let string = JavaLangString::to_rust_string(jvm, &string).await?;

        Ok(string_width(context.system().platform().font(), &string, 10.0) as _)
    }

    #[method(public)]
    async fn substring_width(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        _: ClassInstanceRef<Self>,
        string: ClassInstanceRef<String>,
        offset: i32,
        len: i32,
    ) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Font::substringWidth({string:?}, {offset:?}, {len:?})");

        let string = JavaLangString::to_rust_string(jvm, &string).await?;
        let substring = string.chars().skip(offset as usize).take(len as usize).collect::<RustString>();

        Ok(string_width(context.system().platform().font(), &substring, 10.0) as _)
    }

    #[method(public)]
    async fn char_width(_: &Jvm, context: &mut WieJvmContext, _: ClassInstanceRef<Self>, char: JavaChar) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Font::charWidth({char:?})");

        let string = RustString::from_utf16(&[char]).unwrap();

        Ok(string_width(context.system().platform().font(), &string, 10.0) as _)
    }

    #[method(public)]
    async fn chars_width(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        _: ClassInstanceRef<Self>,
        chars: ClassInstanceRef<Array<JavaChar>>,
        offset: i32,
        len: i32,
    ) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Font::charsWidth({chars:?}, {offset:?}, {len:?})");

        let chars = jvm.load_array(&chars, offset as _, len as _).await?;
        let string = RustString::from_utf16(&chars).unwrap();

        Ok(string_width(context.system().platform().font(), &string, 10.0) as _)
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, JavaError, runtime::JavaLangString};

    use test_utils::run_jvm_test;
    use wie_util::Result;

    use super::Font;
    use crate::get_protos;

    #[test]
    fn font_reports_requested_attributes() -> Result<()> {
        run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            const CLASS: &str = "javax/microedition/lcdui/Font";
            let font: ClassInstanceRef<Font> = jvm
                .invoke_static(CLASS, "getFont", "(III)Ljavax/microedition/lcdui/Font;", (32, 7, 16))
                .await?;
            for (getter, expected) in [("getFace", 32), ("getStyle", 7), ("getSize", 16)] {
                assert_eq!(jvm.invoke_virtual::<_, i32>(&font, CLASS, getter, "()I", ()).await?, expected, "{getter}");
            }
            for (getter, expected) in [("isPlain", false), ("isBold", true), ("isItalic", true), ("isUnderlined", true)] {
                assert_eq!(
                    jvm.invoke_virtual::<_, bool>(&font, CLASS, getter, "()Z", ()).await?,
                    expected,
                    "{getter}"
                );
            }

            let invalid = jvm
                .invoke_static::<_, ClassInstanceRef<Font>>(CLASS, "getFont", "(III)Ljavax/microedition/lcdui/Font;", (32, 8, 16))
                .await;
            let Err(JavaError::JavaException(exception)) = invalid else {
                panic!("Invalid style was accepted");
            };
            assert!(jvm.is_instance(&*exception, "java/lang/IllegalArgumentException"));

            let default: ClassInstanceRef<Font> = jvm
                .invoke_static(CLASS, "getDefaultFont", "()Ljavax/microedition/lcdui/Font;", ())
                .await?;
            assert!(jvm.invoke_virtual::<_, bool>(&default, CLASS, "isPlain", "()Z", ()).await?);
            assert_eq!(jvm.invoke_virtual::<_, i32>(&default, CLASS, "getHeight", "()I", ()).await?, 12);
            assert_eq!(jvm.invoke_virtual::<_, i32>(&default, CLASS, "getBaselinePosition", "()I", ()).await?, 10);
            let text = JavaLangString::from_rust_string(&jvm, "ABC").await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&default, CLASS, "stringWidth", "(Ljava/lang/String;)I", (text,))
                    .await?,
                20
            );
            Ok(())
        })
    }
}
