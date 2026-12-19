use alloc::{format, string::String as RustString};

use jiff::{
    Timestamp,
    civil::{self, DateTime, Time},
    tz::Offset,
};
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{
    lang::String,
    util::{Date, TimeZone},
};

use wie_backend::canvas::string_width;
use wie_jvm_support::WieJvmContext;

use crate::classes::{
    javax::microedition::lcdui::{Font, Graphics, Item},
    net::wie::MIDPKeyCode,
};

const INSET: i32 = 2;
const LEFT_TOP: i32 = 4 | 16;
const BORDER_COLOR: i32 = 0x596773;
const DATE: i32 = 1;
const TIME: i32 = 2;
const DATE_TIME: i32 = 3;
// TIME mode values carry their time of day on this date in the field's time zone.
const ZERO_EPOCH: civil::Date = civil::date(1970, 1, 1);

// class javax.microedition.lcdui.DateField
#[java_class(name = "javax/microedition/lcdui/DateField", extends = "javax/microedition/lcdui/Item", public)]
pub struct DateField {
    #[field(public, static, final)]
    DATE: i32,
    #[field(public, static, final)]
    TIME: i32,
    #[field(public, static, final)]
    DATE_TIME: i32,
    #[field(private)]
    date: ClassInstanceRef<Date>,
    #[field(private)]
    mode: i32,
    #[field(private)]
    timeZone: ClassInstanceRef<TimeZone>,
}

#[java_methods]
impl DateField {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.DateField::<clinit>()");

        jvm.put_static_field("javax/microedition/lcdui/DateField", "DATE", "I", DATE).await?;
        jvm.put_static_field("javax/microedition/lcdui/DateField", "TIME", "I", TIME).await?;
        jvm.put_static_field("javax/microedition/lcdui/DateField", "DATE_TIME", "I", DATE_TIME)
            .await?;

        Ok(())
    }

    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        mode: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.DateField::<init>({this:?}, {label:?}, {mode})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/DateField",
            "<init>",
            "(Ljava/lang/String;ILjava/util/TimeZone;)V",
            (label, mode, None),
        )
        .await
    }

    #[method(constructor, public)]
    async fn init_with_time_zone(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        mode: i32,
        time_zone: ClassInstanceRef<TimeZone>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.DateField::<init>({this:?}, {label:?}, {mode}, {time_zone:?})");

        Self::check_mode(jvm, mode).await?;
        let time_zone = if time_zone.is_null() {
            jvm.invoke_static("java/util/TimeZone", "getDefault", "()Ljava/util/TimeZone;", ())
                .await?
        } else {
            time_zone
        };

        let _: () = jvm.invoke_special(&this, "javax/microedition/lcdui/Item", "<init>", "()V", ()).await?;
        let _: () = jvm
            .invoke_special(&this, "javax/microedition/lcdui/Item", "setLabel", "(Ljava/lang/String;)V", (label,))
            .await?;
        jvm.put_field(&this, "javax/microedition/lcdui/DateField", "mode", "I", mode).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/DateField", "timeZone", "Ljava/util/TimeZone;", time_zone)
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn get_date(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Date>> {
        tracing::debug!("javax.microedition.lcdui.DateField::getDate({this:?})");

        let date: ClassInstanceRef<Date> = jvm
            .get_field(&this, "javax/microedition/lcdui/DateField", "date", "Ljava/util/Date;")
            .await?;
        if date.is_null() {
            return Ok(date);
        }
        // The caller gets its own copy so that changing it does not change the field.
        let time: i64 = jvm.invoke_virtual(&date, "java/util/Date", "getTime", "()J", ()).await?;
        Ok(jvm.new_class("java/util/Date", "(J)V", (time,)).await?.into())
    }

    #[method(public)]
    async fn set_date(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, date: ClassInstanceRef<Date>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.DateField::setDate({this:?}, {date:?})");

        if date.is_null() {
            return Self::store(jvm, &this, None).await;
        }
        let mode: i32 = jvm.get_field(&this, "javax/microedition/lcdui/DateField", "mode", "I").await?;
        let date_time = Self::local_date_time(jvm, &this, &date).await?;
        // A TIME mode value whose date is not the zero epoch leaves the field not initialized.
        if mode == TIME && date_time.date() != ZERO_EPOCH {
            return Self::store(jvm, &this, None).await;
        }
        Self::store(jvm, &this, Some(Self::project(date_time, mode))).await
    }

    #[method(public)]
    async fn get_input_mode(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.DateField::getInputMode({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/DateField", "mode", "I").await
    }

    #[method(public)]
    async fn set_input_mode(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, mode: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.DateField::setInputMode({this:?}, {mode})");

        Self::check_mode(jvm, mode).await?;
        let value = Self::value(jvm, &this).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/DateField", "mode", "I", mode).await?;
        // The value keeps only the components the new mode shows.
        Self::store(jvm, &this, value.map(|date_time| Self::project(date_time, mode))).await?;
        // The new mode formats to a different width.
        jvm.invoke_virtual(&this, "javax/microedition/lcdui/Item", "invalidate", "(Z)V", (true,))
            .await
    }

    async fn check_mode(jvm: &Jvm, mode: i32) -> JvmResult<()> {
        if !matches!(mode, DATE | TIME | DATE_TIME) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid input mode").await);
        }
        Ok(())
    }

    // DateField keeps minutes as its finest unit; DATE drops the time of day and TIME the date.
    fn project(date_time: DateTime, mode: i32) -> DateTime {
        let time = civil::time(date_time.hour(), date_time.minute(), 0, 0);
        match mode {
            DATE => date_time.date().to_datetime(Time::midnight()),
            TIME => ZERO_EPOCH.to_datetime(time),
            _ => date_time.date().to_datetime(time),
        }
    }

    fn format(date_time: DateTime, mode: i32) -> RustString {
        let time = format!("{:02}:{:02}", date_time.hour(), date_time.minute());
        match mode {
            DATE => format!("{}", date_time.date()),
            TIME => time,
            _ => format!("{} {time}", date_time.date()),
        }
    }

    fn parse(text: &str, mode: i32) -> Option<DateTime> {
        let date_time = match mode {
            DATE => text.parse::<civil::Date>().ok()?.to_datetime(Time::midnight()),
            TIME => ZERO_EPOCH.to_datetime(text.parse().ok()?),
            _ => text.parse().ok()?,
        };
        Some(Self::project(date_time, mode))
    }

    async fn offset(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Offset> {
        let time_zone: ClassInstanceRef<TimeZone> = jvm
            .get_field(this, "javax/microedition/lcdui/DateField", "timeZone", "Ljava/util/TimeZone;")
            .await?;
        let raw_offset: i32 = jvm.invoke_virtual(&time_zone, "java/util/TimeZone", "getRawOffset", "()I", ()).await?;
        let Ok(offset) = Offset::from_seconds(raw_offset / 1000) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Time zone offset out of range").await);
        };
        Ok(offset)
    }

    async fn local_date_time(jvm: &Jvm, this: &ClassInstanceRef<Self>, date: &ClassInstanceRef<Date>) -> JvmResult<DateTime> {
        let time: i64 = jvm.invoke_virtual(date, "java/util/Date", "getTime", "()J", ()).await?;
        let Ok(timestamp) = Timestamp::from_millisecond(time) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Date out of range").await);
        };
        Ok(Self::offset(jvm, this).await?.to_datetime(timestamp))
    }

    async fn value(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Option<DateTime>> {
        let date: ClassInstanceRef<Date> = jvm
            .get_field(this, "javax/microedition/lcdui/DateField", "date", "Ljava/util/Date;")
            .await?;
        if date.is_null() {
            return Ok(None);
        }
        Ok(Some(Self::local_date_time(jvm, this, &date).await?))
    }

    async fn store(jvm: &Jvm, this: &ClassInstanceRef<Self>, date_time: Option<DateTime>) -> JvmResult<()> {
        let date: ClassInstanceRef<Date> = match date_time {
            Some(date_time) => {
                let Ok(timestamp) = Self::offset(jvm, this).await?.to_timestamp(date_time) else {
                    return Err(jvm.exception("java/lang/IllegalArgumentException", "Date out of range").await);
                };
                jvm.new_class("java/util/Date", "(J)V", (timestamp.as_millisecond(),)).await?.into()
            }
            None => None.into(),
        };
        jvm.put_field(this, "javax/microedition/lcdui/DateField", "date", "Ljava/util/Date;", date)
            .await?;
        jvm.invoke_virtual(this, "javax/microedition/lcdui/Item", "invalidate", "(Z)V", (false,))
            .await
    }

    #[method]
    async fn minimum_content_width(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.DateField::minimumContentWidth({this:?})");

        Ok(24)
    }

    #[method]
    async fn minimum_content_height(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.DateField::minimumContentHeight({this:?})");

        Ok(Font::HEIGHT + INSET * 2)
    }

    #[method]
    async fn preferred_content_width(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.DateField::preferredContentWidth({this:?})");

        let mode: i32 = jvm.get_field(&this, "javax/microedition/lcdui/DateField", "mode", "I").await?;
        // Every value of a mode formats to the same digit pattern, so the zero epoch measures them all.
        let text = Self::format(ZERO_EPOCH.to_datetime(Time::midnight()), mode);
        Ok(string_width(context.system().platform().font(), &text, 10.0).ceil() as i32 + INSET * 2)
    }

    #[method]
    async fn preferred_content_height(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.DateField::preferredContentHeight({this:?}, {width})");

        Ok(Font::HEIGHT + INSET * 2)
    }

    #[allow(clippy::too_many_arguments)]
    #[method]
    async fn paint_content(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        graphics: ClassInstanceRef<Graphics>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        focused: bool,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.DateField::paintContent({this:?}, {graphics:?}, {x}, {y}, {width}, {height}, {focused})");

        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let _: () = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (BORDER_COLOR,))
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &graphics,
                "javax/microedition/lcdui/Graphics",
                "drawRect",
                "(IIII)V",
                (x, y, width - 1, height - 1),
            )
            .await?;

        let Some(date_time) = Self::value(jvm, &this).await? else {
            return Ok(());
        };
        let mode: i32 = jvm.get_field(&this, "javax/microedition/lcdui/DateField", "mode", "I").await?;
        let font: ClassInstanceRef<Font> = jvm
            .invoke_static("javax/microedition/lcdui/Font", "getDefaultFont", "()Ljavax/microedition/lcdui/Font;", ())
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
        let _: () = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (Item::TEXT_COLOR,))
            .await?;
        let text = JavaLangString::from_rust_string(jvm, &Self::format(date_time, mode)).await?;
        jvm.invoke_virtual(
            &graphics,
            "javax/microedition/lcdui/Graphics",
            "drawString",
            "(Ljava/lang/String;III)V",
            (text, x + INSET, y + INSET, LEFT_TOP),
        )
        .await
    }

    #[method]
    async fn is_focusable(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.lcdui.DateField::isFocusable({this:?})");

        Ok(true)
    }

    #[method]
    async fn handle_item_key(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, key: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.DateField::handleItemKey({this:?}, {key})");

        if key != MIDPKeyCode::FIRE as i32 {
            return Ok(0);
        }
        let mode: i32 = jvm.get_field(&this, "javax/microedition/lcdui/DateField", "mode", "I").await?;
        let current = Self::value(jvm, &this).await?;
        // A field without a value opens the editor at the current time so the user sees the expected format.
        let initial = match current {
            Some(date_time) => date_time,
            None => {
                let now: ClassInstanceRef<Date> = jvm.new_class("java/util/Date", "()V", ()).await?.into();
                Self::local_date_time(jvm, &this, &now).await?
            }
        };
        let Some(text) = context.system().platform().text_input(&Self::format(initial, mode)).await else {
            return Ok(Item::INPUT_HANDLED);
        };
        let Some(date_time) = Self::parse(text.trim(), mode) else {
            tracing::warn!("Ignoring date input {text:?} in mode {mode}");
            return Ok(Item::INPUT_HANDLED);
        };
        if current == Some(date_time) {
            return Ok(Item::INPUT_HANDLED);
        }
        Self::store(jvm, &this, Some(date_time)).await?;
        Ok(Item::INPUT_HANDLED | Item::INPUT_CHANGED)
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, JavaError, Jvm, Result as JvmResult, runtime::JavaLangString};
    use rustjava_runtime::classes::java::util::{Date, TimeZone};
    use test_utils::run_jvm_test;
    use wie_util::Result;

    use super::{DATE, DATE_TIME, DateField, TIME};
    use crate::get_protos;

    const HOUR: i64 = 3_600_000;
    const DAY: i64 = 24 * HOUR;

    async fn date_millis(jvm: &Jvm, field: &ClassInstanceRef<DateField>) -> JvmResult<Option<i64>> {
        let date: ClassInstanceRef<Date> = jvm
            .invoke_virtual(field, "javax/microedition/lcdui/DateField", "getDate", "()Ljava/util/Date;", ())
            .await?;
        if date.is_null() {
            return Ok(None);
        }
        Ok(Some(jvm.invoke_virtual(&date, "java/util/Date", "getTime", "()J", ()).await?))
    }

    #[test]
    fn input_mode_keeps_only_its_components_in_the_field_time_zone() -> Result<()> {
        run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            let id = JavaLangString::from_rust_string(&jvm, "KST").await?;
            let time_zone: ClassInstanceRef<TimeZone> = jvm
                .invoke_static("java/util/TimeZone", "getTimeZone", "(Ljava/lang/String;)Ljava/util/TimeZone;", (id,))
                .await?;
            let field: ClassInstanceRef<DateField> = jvm
                .new_class(
                    "javax/microedition/lcdui/DateField",
                    "(Ljava/lang/String;ILjava/util/TimeZone;)V",
                    (None, DATE_TIME, time_zone),
                )
                .await?
                .into();
            assert_eq!(date_millis(&jvm, &field).await?, None);

            // 2000-01-01 20:30:45.500 in KST (UTC+9)
            let time = 10_957 * DAY + 11 * HOUR + 30 * 60_000 + 45_500;
            let date = jvm.new_class("java/util/Date", "(J)V", (time,)).await?;
            let _: () = jvm
                .invoke_virtual(&field, "javax/microedition/lcdui/DateField", "setDate", "(Ljava/util/Date;)V", (date,))
                .await?;
            assert_eq!(date_millis(&jvm, &field).await?, Some(time - 45_500));

            let _: () = jvm
                .invoke_virtual(&field, "javax/microedition/lcdui/DateField", "setInputMode", "(I)V", (TIME,))
                .await?;
            assert_eq!(date_millis(&jvm, &field).await?, Some(20 * HOUR + 30 * 60_000 - 9 * HOUR));

            let _: () = jvm
                .invoke_virtual(&field, "javax/microedition/lcdui/DateField", "setInputMode", "(I)V", (DATE,))
                .await?;
            assert_eq!(date_millis(&jvm, &field).await?, Some(-9 * HOUR));

            let date = jvm.new_class("java/util/Date", "(J)V", (time,)).await?;
            let _: () = jvm
                .invoke_virtual(&field, "javax/microedition/lcdui/DateField", "setDate", "(Ljava/util/Date;)V", (date,))
                .await?;
            assert_eq!(date_millis(&jvm, &field).await?, Some(10_957 * DAY - 9 * HOUR));

            let _: () = jvm
                .invoke_virtual(&field, "javax/microedition/lcdui/DateField", "setInputMode", "(I)V", (TIME,))
                .await?;
            let date = jvm.new_class("java/util/Date", "(J)V", (time,)).await?;
            let _: () = jvm
                .invoke_virtual(&field, "javax/microedition/lcdui/DateField", "setDate", "(Ljava/util/Date;)V", (date,))
                .await?;
            assert_eq!(date_millis(&jvm, &field).await?, None);

            let invalid: JvmResult<()> = jvm
                .invoke_virtual(&field, "javax/microedition/lcdui/DateField", "setInputMode", "(I)V", (0,))
                .await;
            let Err(JavaError::JavaException(exception)) = invalid else {
                panic!("invalid input mode accepted");
            };
            assert!(jvm.is_instance(&*exception, "java/lang/IllegalArgumentException"));
            Ok(())
        })
    }
}
