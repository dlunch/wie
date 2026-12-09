use alloc::{string::String as RustString, vec::Vec};

use jvm::{Array, ClassInstanceRef, JavaChar, JavaError, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_backend::text_layout::wrap;
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::{
    javax::microedition::lcdui::{Canvas, Font, Graphics},
    net::wie::MIDPKeyCode,
};

const IM_NONE: i32 = 0;
const IM_ROMAN_CAPS: i32 = 1;
const IM_ROMAN_SMALL: i32 = 2;
const IM_NUMERIC: i32 = 4;
const IM_SYMBOL: i32 = 8;
const IM_KOREAN: i32 = 32;

// class mmpp.microedition.lcdui.ET
#[java_class(name = "mmpp/microedition/lcdui/ET", extends = "javax/microedition/lcdui/TextField")]
pub struct ET;

#[java_methods]
impl ET {
    #[method(constructor)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        text: ClassInstanceRef<String>,
        max_size: i32,
        constraints: i32,
    ) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.ET::<init>({this:?}, {label:?}, {text:?}, {max_size}, {constraints})");
        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/TextField",
            "<init>",
            "(Ljava/lang/String;Ljava/lang/String;II)V",
            (label, text, max_size, constraints),
        )
        .await
    }
}

// class mmpp.microedition.lcdui.TextFieldX
#[java_class(name = "mmpp/microedition/lcdui/TextFieldX", extends = "java/lang/Object", public)]
pub struct TextFieldX {
    #[field(public, static, final)]
    IM_NONE: i32,
    #[field(public, static, final)]
    IM_ROMAN_CAPS: i32,
    #[field(public, static, final)]
    IM_ROMAN_SMALL: i32,
    #[field(public, static, final)]
    IM_NUMERIC: i32,
    #[field(public, static, final)]
    IM_SYMBOL: i32,
    #[field(public, static, final)]
    IM_KOREAN: i32,
    #[field(protected)]
    eT: ClassInstanceRef<ET>,
    #[field(private)]
    owner: ClassInstanceRef<Canvas>,
    #[field(private)]
    width: i32,
    #[field(private)]
    maxRow: i32,
    #[field(private)]
    font: ClassInstanceRef<Font>,
    #[field(private)]
    focused: bool,
    #[field(private)]
    modeIndex: i32,
}

#[java_methods]
impl TextFieldX {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::<clinit>()");
        jvm.put_static_field("mmpp/microedition/lcdui/TextFieldX", "IM_NONE", "I", IM_NONE)
            .await?;
        jvm.put_static_field("mmpp/microedition/lcdui/TextFieldX", "IM_ROMAN_CAPS", "I", IM_ROMAN_CAPS)
            .await?;
        jvm.put_static_field("mmpp/microedition/lcdui/TextFieldX", "IM_ROMAN_SMALL", "I", IM_ROMAN_SMALL)
            .await?;
        jvm.put_static_field("mmpp/microedition/lcdui/TextFieldX", "IM_NUMERIC", "I", IM_NUMERIC)
            .await?;
        jvm.put_static_field("mmpp/microedition/lcdui/TextFieldX", "IM_SYMBOL", "I", IM_SYMBOL)
            .await?;
        jvm.put_static_field("mmpp/microedition/lcdui/TextFieldX", "IM_KOREAN", "I", IM_KOREAN)
            .await
    }

    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        text: ClassInstanceRef<String>,
        max_size: i32,
        constraints: i32,
    ) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::<init>({this:?}, {label:?}, {text:?}, {max_size}, {constraints})");
        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let editor = jvm
            .new_class(
                "mmpp/microedition/lcdui/ET",
                "(Ljava/lang/String;Ljava/lang/String;II)V",
                (label, text, max_size, constraints),
            )
            .await?;
        jvm.put_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;", editor)
            .await?;
        let font: ClassInstanceRef<Font> = jvm
            .invoke_static("javax/microedition/lcdui/Font", "getDefaultFont", "()Ljavax/microedition/lcdui/Font;", ())
            .await?;
        jvm.put_field(
            &this,
            "mmpp/microedition/lcdui/TextFieldX",
            "font",
            "Ljavax/microedition/lcdui/Font;",
            font,
        )
        .await?;
        jvm.put_field(
            &this,
            "mmpp/microedition/lcdui/TextFieldX",
            "width",
            "I",
            context.system().platform().screen().width() as i32,
        )
        .await?;
        jvm.put_field(&this, "mmpp/microedition/lcdui/TextFieldX", "maxRow", "I", 1).await
    }

    #[method(public)]
    async fn get_owner(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Canvas>> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getOwner({this:?})");
        jvm.get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "owner", "Ljavax/microedition/lcdui/Canvas;")
            .await
    }

    #[method(public)]
    async fn get_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getWidth({this:?})");
        jvm.get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "width", "I").await
    }

    #[method(public)]
    async fn get_max_row(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getMaxRow({this:?})");
        jvm.get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "maxRow", "I").await
    }

    #[method(public)]
    async fn get_font(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Font>> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getFont({this:?})");
        jvm.get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "font", "Ljavax/microedition/lcdui/Font;")
            .await
    }

    #[method(public)]
    async fn has_focus(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::hasFocus({this:?})");
        jvm.get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "focused", "Z").await
    }

    #[method(public)]
    async fn set_owner(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, owner: ClassInstanceRef<Canvas>) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::setOwner({this:?}, {owner:?})");
        jvm.put_field(
            &this,
            "mmpp/microedition/lcdui/TextFieldX",
            "owner",
            "Ljavax/microedition/lcdui/Canvas;",
            owner,
        )
        .await
    }

    #[method(public)]
    async fn set_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::setWidth({this:?}, {width})");
        if width <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Non-positive width").await);
        }
        jvm.put_field(&this, "mmpp/microedition/lcdui/TextFieldX", "width", "I", width).await
    }

    #[method(public)]
    async fn set_max_row(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, max_row: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::setMaxRow({this:?}, {max_row})");
        if max_row <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Non-positive maxRow").await);
        }
        jvm.put_field(&this, "mmpp/microedition/lcdui/TextFieldX", "maxRow", "I", max_row).await
    }

    #[method(public)]
    async fn set_focus(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, focused: bool) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::setFocus({this:?}, {focused})");
        jvm.put_field(&this, "mmpp/microedition/lcdui/TextFieldX", "focused", "Z", focused).await
    }

    #[method(public)]
    async fn set_font(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, font: ClassInstanceRef<Font>) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::setFont({this:?}, {font:?})");
        let font: ClassInstanceRef<Font> = if font.is_null() {
            jvm.invoke_static("javax/microedition/lcdui/Font", "getDefaultFont", "()Ljavax/microedition/lcdui/Font;", ())
                .await?
        } else {
            font
        };
        jvm.put_field(
            &this,
            "mmpp/microedition/lcdui/TextFieldX",
            "font",
            "Ljavax/microedition/lcdui/Font;",
            font,
        )
        .await
    }

    #[method(public)]
    async fn get_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getHeight({this:?})");
        let font: ClassInstanceRef<Font> = jvm
            .invoke_virtual(
                &this,
                "mmpp/microedition/lcdui/TextFieldX",
                "getFont",
                "()Ljavax/microedition/lcdui/Font;",
                (),
            )
            .await?;
        let line_height: i32 = jvm.invoke_virtual(&font, "javax/microedition/lcdui/Font", "getHeight", "()I", ()).await?;
        let rows: i32 = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getMaxRow", "()I", ())
            .await?;
        Ok(line_height.saturating_mul(rows).saturating_add(4))
    }

    #[method(public)]
    async fn get_string(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getString({this:?})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(&editor, "javax/microedition/lcdui/TextField", "getString", "()Ljava/lang/String;", ())
            .await
    }

    #[method(public)]
    async fn set_string(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, text: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::setString({this:?}, {text:?})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(
            &editor,
            "javax/microedition/lcdui/TextField",
            "setString",
            "(Ljava/lang/String;)V",
            (text,),
        )
        .await
    }

    #[method(public)]
    async fn get_chars(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, data: ClassInstanceRef<Array<JavaChar>>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getChars({this:?}, {data:?})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(&editor, "javax/microedition/lcdui/TextField", "getChars", "([C)I", (data,))
            .await
    }

    #[method(public)]
    async fn set_chars(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        data: ClassInstanceRef<Array<JavaChar>>,
        offset: i32,
        length: i32,
    ) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::setChars({this:?}, {data:?}, {offset}, {length})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(
            &editor,
            "javax/microedition/lcdui/TextField",
            "setChars",
            "([CII)V",
            (data, offset, length),
        )
        .await
    }

    #[method(name = "insert", public)]
    async fn insert_string(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        text: ClassInstanceRef<String>,
        position: i32,
    ) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::insert({this:?}, {text:?}, {position})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(
            &editor,
            "javax/microedition/lcdui/TextField",
            "insert",
            "(Ljava/lang/String;I)V",
            (text, position),
        )
        .await
    }

    #[method(name = "insert", public)]
    async fn insert_chars(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        data: ClassInstanceRef<Array<JavaChar>>,
        offset: i32,
        length: i32,
        position: i32,
    ) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::insert({this:?}, {data:?}, {offset}, {length}, {position})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(
            &editor,
            "javax/microedition/lcdui/TextField",
            "insert",
            "([CIII)V",
            (data, offset, length, position),
        )
        .await
    }

    #[method(public)]
    async fn delete(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, offset: i32, length: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::delete({this:?}, {offset}, {length})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(&editor, "javax/microedition/lcdui/TextField", "delete", "(II)V", (offset, length))
            .await
    }

    #[method(public)]
    async fn size(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::size({this:?})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(&editor, "javax/microedition/lcdui/TextField", "size", "()I", ()).await
    }

    #[method(public)]
    async fn get_caret_position(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getCaretPosition({this:?})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(&editor, "javax/microedition/lcdui/TextField", "getCaretPosition", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_max_size(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getMaxSize({this:?})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(&editor, "javax/microedition/lcdui/TextField", "getMaxSize", "()I", ())
            .await
    }

    #[method(public)]
    async fn set_max_size(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, max_size: i32) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::setMaxSize({this:?}, {max_size})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(&editor, "javax/microedition/lcdui/TextField", "setMaxSize", "(I)I", (max_size,))
            .await
    }

    #[method(public)]
    async fn get_constraints(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getConstraints({this:?})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(&editor, "javax/microedition/lcdui/TextField", "getConstraints", "()I", ())
            .await
    }

    #[method(public)]
    async fn set_constraints(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, constraints: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::setConstraints({this:?}, {constraints})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        jvm.invoke_virtual(&editor, "javax/microedition/lcdui/TextField", "setConstraints", "(I)V", (constraints,))
            .await
    }

    async fn input_modes(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<&'static [i32]> {
        let focused: bool = jvm
            .invoke_virtual(this, "mmpp/microedition/lcdui/TextFieldX", "hasFocus", "()Z", ())
            .await?;
        if !focused {
            return Ok(&[IM_NONE]);
        }
        let constraints: i32 = jvm
            .invoke_virtual(this, "mmpp/microedition/lcdui/TextFieldX", "getConstraints", "()I", ())
            .await?;
        let uneditable: i32 = jvm.get_static_field("javax/microedition/lcdui/TextField", "UNEDITABLE", "I").await?;
        if constraints & uneditable != 0 {
            return Ok(&[IM_NONE]);
        }
        let mask: i32 = jvm.get_static_field("javax/microedition/lcdui/TextField", "CONSTRAINT_MASK", "I").await?;
        let numeric: i32 = jvm.get_static_field("javax/microedition/lcdui/TextField", "NUMERIC", "I").await?;
        let phone: i32 = jvm.get_static_field("javax/microedition/lcdui/TextField", "PHONENUMBER", "I").await?;
        let decimal: i32 = jvm.get_static_field("javax/microedition/lcdui/TextField", "DECIMAL", "I").await?;
        if [numeric, phone, decimal].contains(&(constraints & mask)) {
            return Ok(&[IM_NUMERIC]);
        }
        Ok(&[IM_KOREAN, IM_ROMAN_CAPS, IM_ROMAN_SMALL, IM_NUMERIC, IM_SYMBOL])
    }

    #[method(public)]
    async fn get_input_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::getInputMode({this:?})");
        let modes = Self::input_modes(jvm, &this).await?;
        let index: i32 = jvm.get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "modeIndex", "I").await?;
        Ok(modes[index as usize % modes.len()])
    }

    #[method(public)]
    async fn next_input_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::nextInputMode({this:?})");
        let modes = Self::input_modes(jvm, &this).await?;
        if modes.len() == 1 {
            return Ok(modes[0]);
        }
        let index: i32 = jvm.get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "modeIndex", "I").await?;
        let next = (index as usize + 1) % modes.len();
        jvm.put_field(&this, "mmpp/microedition/lcdui/TextFieldX", "modeIndex", "I", next as i32)
            .await?;
        Ok(modes[next])
    }

    #[method(public)]
    async fn key_pressed(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, key_code: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::keyPressed({this:?}, {key_code})");
        let mode: i32 = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getInputMode", "()I", ())
            .await?;
        if mode == IM_NONE {
            return Ok(());
        }
        let current: ClassInstanceRef<String> = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getString", "()Ljava/lang/String;", ())
            .await?;
        let units = JavaLangString::to_utf16(jvm, &current).await?;
        let size = units.len() as i32;
        let edit: JvmResult<()> = if matches!(Canvas::key_from_code(jvm, key_code).await?, Some(MIDPKeyCode::CLEAR)) {
            let Some(ch) = char::decode_utf16(units.iter().copied()).last() else {
                return Ok(());
            };
            let length = ch.map(|c| c.len_utf16() as i32).unwrap_or(1);
            jvm.invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "delete", "(II)V", (size - length, length))
                .await
        } else {
            let Ok(key @ (b'0'..=b'9' | b'*' | b'#')) = u8::try_from(key_code) else {
                return Ok(());
            };
            let max_size: i32 = jvm
                .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getMaxSize", "()I", ())
                .await?;
            if size >= max_size {
                return Ok(());
            }
            let text = if mode == IM_NUMERIC {
                if !key.is_ascii_digit() {
                    let constraints: i32 = jvm
                        .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getConstraints", "()I", ())
                        .await?;
                    let mask: i32 = jvm.get_static_field("javax/microedition/lcdui/TextField", "CONSTRAINT_MASK", "I").await?;
                    let phone: i32 = jvm.get_static_field("javax/microedition/lcdui/TextField", "PHONENUMBER", "I").await?;
                    if constraints & mask != phone {
                        return Ok(());
                    }
                }
                RustString::from(char::from(key))
            } else {
                let Some(mut text) = context.system().platform().text_input("").await else {
                    return Ok(());
                };
                match mode {
                    IM_ROMAN_CAPS | IM_ROMAN_SMALL => {
                        text.retain(|c| c.is_ascii_alphabetic() || c == ' ');
                        if mode == IM_ROMAN_CAPS {
                            text.make_ascii_uppercase();
                        } else {
                            text.make_ascii_lowercase();
                        }
                    }
                    IM_SYMBOL => text.retain(|c| !c.is_alphanumeric()),
                    _ => (),
                }
                text
            };
            let mut added = Vec::new();
            for ch in text.chars() {
                if added.len() + ch.len_utf16() > (max_size - size) as usize {
                    break;
                }
                added.extend_from_slice(ch.encode_utf16(&mut [0; 2]));
            }
            if added.is_empty() {
                return Ok(());
            }
            let added = JavaLangString::from_utf16(jvm, added).await?;
            jvm.invoke_virtual(
                &this,
                "mmpp/microedition/lcdui/TextFieldX",
                "insert",
                "(Ljava/lang/String;I)V",
                (added, size),
            )
            .await
        };
        // Ignore keypad edits that would leave invalid contents, e.g. a bare numeric sign.
        if matches!(&edit, Err(JavaError::JavaException(e)) if jvm.is_instance(&**e, "java/lang/IllegalArgumentException")) {
            return Ok(());
        }
        edit?;
        let owner: ClassInstanceRef<Canvas> = jvm
            .invoke_virtual(
                &this,
                "mmpp/microedition/lcdui/TextFieldX",
                "getOwner",
                "()Ljavax/microedition/lcdui/Canvas;",
                (),
            )
            .await?;
        if !owner.is_null() {
            let _: () = jvm
                .invoke_virtual(&owner, "javax/microedition/lcdui/Canvas", "repaint", "()V", ())
                .await?;
        }
        Ok(())
    }

    #[method(public)]
    async fn key_released(_jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, key_code: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::keyReleased({this:?}, {key_code})");
        Ok(())
    }

    #[method(public)]
    async fn key_repeated(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, key_code: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::keyRepeated({this:?}, {key_code})");
        let mode: i32 = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getInputMode", "()I", ())
            .await?;
        if mode == IM_NUMERIC || matches!(Canvas::key_from_code(jvm, key_code).await?, Some(MIDPKeyCode::CLEAR)) {
            let _: () = jvm
                .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "keyPressed", "(I)V", (key_code,))
                .await?;
        }
        Ok(())
    }

    #[method(public)]
    async fn paint(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("mmpp.microedition.lcdui.TextFieldX::paint({this:?}, {graphics:?})");
        let editor: ClassInstanceRef<ET> = jvm
            .get_field(&this, "mmpp/microedition/lcdui/TextFieldX", "eT", "Lmmpp/microedition/lcdui/ET;")
            .await?;
        let width: i32 = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getWidth", "()I", ())
            .await?;
        let height: i32 = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getHeight", "()I", ())
            .await?;
        let rows: i32 = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getMaxRow", "()I", ())
            .await?;
        let font: ClassInstanceRef<Font> = jvm
            .invoke_virtual(
                &this,
                "mmpp/microedition/lcdui/TextFieldX",
                "getFont",
                "()Ljavax/microedition/lcdui/Font;",
                (),
            )
            .await?;
        let line_height: i32 = jvm.invoke_virtual(&font, "javax/microedition/lcdui/Font", "getHeight", "()I", ()).await?;
        let label: ClassInstanceRef<String> = jvm
            .invoke_virtual(&editor, "javax/microedition/lcdui/Item", "getLabel", "()Ljava/lang/String;", ())
            .await?;
        let mut display = if label.is_null() {
            RustString::new()
        } else {
            JavaLangString::to_rust_string(jvm, &label).await?
        };
        if !display.is_empty() {
            display.push(' ');
        }
        let text: ClassInstanceRef<String> = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getString", "()Ljava/lang/String;", ())
            .await?;
        let constraints: i32 = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "getConstraints", "()I", ())
            .await?;
        let password: i32 = jvm.get_static_field("javax/microedition/lcdui/TextField", "PASSWORD", "I").await?;
        if constraints & password != 0 {
            display.push_str(&"*".repeat(JavaLangString::to_utf16(jvm, &text).await?.len()));
        } else {
            display.push_str(&JavaLangString::to_rust_string(jvm, &text).await?);
        }
        let focused: bool = jvm
            .invoke_virtual(&this, "mmpp/microedition/lcdui/TextFieldX", "hasFocus", "()Z", ())
            .await?;
        if focused {
            display.push('|');
        }
        let lines = wrap(context.system().platform().font(), &display, 10.0, Some((width - 4).max(1)));
        let start = if focused { lines.len().saturating_sub(rows as usize) } else { 0 };
        let saved_font: ClassInstanceRef<Font> = jvm
            .invoke_virtual(
                &graphics,
                "javax/microedition/lcdui/Graphics",
                "getFont",
                "()Ljavax/microedition/lcdui/Font;",
                (),
            )
            .await?;
        let color: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getColor", "()I", ())
            .await?;
        let clip_x: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getClipX", "()I", ())
            .await?;
        let clip_y: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getClipY", "()I", ())
            .await?;
        let clip_width: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getClipWidth", "()I", ())
            .await?;
        let clip_height: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getClipHeight", "()I", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &graphics,
                "javax/microedition/lcdui/Graphics",
                "clipRect",
                "(IIII)V",
                (0, 0, width, height),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (0xffffff,))
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &graphics,
                "javax/microedition/lcdui/Graphics",
                "fillRect",
                "(IIII)V",
                (0, 0, width, height),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (0,))
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &graphics,
                "javax/microedition/lcdui/Graphics",
                "drawRect",
                "(IIII)V",
                (0, 0, width - 1, height - 1),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &graphics,
                "javax/microedition/lcdui/Graphics",
                "setFont",
                "(Ljavax/microedition/lcdui/Font;)V",
                (font,),
            )
            .await?;
        for (row, line) in lines.iter().skip(start).take(rows as usize).enumerate() {
            let line = JavaLangString::from_rust_string(jvm, line).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "javax/microedition/lcdui/Graphics",
                    "drawString",
                    "(Ljava/lang/String;III)V",
                    (line, 2, 2 + row as i32 * line_height, 0),
                )
                .await?;
        }
        let _: () = jvm
            .invoke_virtual(
                &graphics,
                "javax/microedition/lcdui/Graphics",
                "setFont",
                "(Ljavax/microedition/lcdui/Font;)V",
                (saved_font,),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (color,))
            .await?;
        jvm.invoke_virtual(
            &graphics,
            "javax/microedition/lcdui/Graphics",
            "setClip",
            "(IIII)V",
            (clip_x, clip_y, clip_width, clip_height),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_util::Result;

    #[test]
    fn focused_canvas_field_edits_text_in_the_selected_mode() -> Result<()> {
        run_jvm_test_with_system(
            Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]),
            Box::new(TestPlatform::new().with_text_input("가나")),
            |jvm, _| async move {
                let field = jvm
                    .new_class(
                        "mmpp/microedition/lcdui/TextFieldX",
                        "(Ljava/lang/String;Ljava/lang/String;II)V",
                        (None, None, 3, 0),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&field, "mmpp/microedition/lcdui/TextFieldX", "keyPressed", "(I)V", (50,))
                    .await?;
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&field, "mmpp/microedition/lcdui/TextFieldX", "size", "()I", ())
                        .await?,
                    0
                );
                let _: () = jvm
                    .invoke_virtual(&field, "mmpp/microedition/lcdui/TextFieldX", "setFocus", "(Z)V", (true,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&field, "mmpp/microedition/lcdui/TextFieldX", "keyPressed", "(I)V", (50,))
                    .await?;
                for expected in [1, 2, 4] {
                    assert_eq!(
                        jvm.invoke_virtual::<_, i32>(&field, "mmpp/microedition/lcdui/TextFieldX", "nextInputMode", "()I", ())
                            .await?,
                        expected
                    );
                }
                let _: () = jvm
                    .invoke_virtual(&field, "mmpp/microedition/lcdui/TextFieldX", "keyPressed", "(I)V", (51,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&field, "mmpp/microedition/lcdui/TextFieldX", "keyRepeated", "(I)V", (51,))
                    .await?;
                let text: ClassInstanceRef<String> = jvm
                    .invoke_virtual(&field, "mmpp/microedition/lcdui/TextFieldX", "getString", "()Ljava/lang/String;", ())
                    .await?;
                assert_eq!(JavaLangString::to_rust_string(&jvm, &text).await?, "가나3");
                Ok(())
            },
        )
    }
}
