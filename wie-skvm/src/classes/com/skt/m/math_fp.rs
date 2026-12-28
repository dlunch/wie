use alloc::{format, string::String as RustString};
use core::f64::consts::{E, PI};

use jvm::{ClassInstanceRef, JavaValue, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{JavaDescriptor, TypeConverter, java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

/// A `double` that Java code holds as its IEEE 754 bits in a `long`, because CLDC 1.0 has no floating point types.
#[derive(Debug)]
struct FloatingPoint(f64);

impl From<FloatingPoint> for JavaValue {
    fn from(value: FloatingPoint) -> Self {
        JavaValue::Long(value.0.to_bits() as i64)
    }
}

impl TypeConverter<FloatingPoint> for FloatingPoint {
    fn to_rust(_: &Jvm, raw: JavaValue) -> FloatingPoint {
        let raw: i64 = raw.into();
        FloatingPoint(f64::from_bits(raw as u64))
    }

    fn from_rust(_: &Jvm, rust: FloatingPoint) -> JavaValue {
        rust.into()
    }
}

impl JavaDescriptor for FloatingPoint {
    fn descriptor() -> RustString {
        "J".into()
    }
}

// class com.skt.m.MathFP
#[java_class(name = "com/skt/m/MathFP", public, final)]
pub struct MathFP {
    #[field(public, static, final)]
    E: FloatingPoint,
    #[field(public, static, final)]
    MAX_VALUE: FloatingPoint,
    #[field(public, static, final)]
    MIN_VALUE: FloatingPoint,
    #[field(public, static, final)]
    PI: FloatingPoint,
}

#[java_methods]
impl MathFP {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.skt.m.MathFP::<clinit>()");

        jvm.put_static_field("com/skt/m/MathFP", "E", "J", FloatingPoint(E)).await?;
        jvm.put_static_field("com/skt/m/MathFP", "MAX_VALUE", "J", FloatingPoint(f64::MAX))
            .await?;
        jvm.put_static_field("com/skt/m/MathFP", "MIN_VALUE", "J", FloatingPoint(f64::MIN_POSITIVE))
            .await?;
        jvm.put_static_field("com/skt/m/MathFP", "PI", "J", FloatingPoint(PI)).await
    }

    #[method(public, static)]
    async fn abs(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::abs({value:?})");

        Ok(FloatingPoint(value.0.abs()))
    }

    #[method(public, static)]
    async fn acos(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::acos({value:?})");

        Ok(FloatingPoint(libm::acos(value.0)))
    }

    #[method(public, static)]
    async fn add(_jvm: &Jvm, _context: &mut WieJvmContext, a: FloatingPoint, b: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::add({a:?}, {b:?})");

        Ok(FloatingPoint(a.0 + b.0))
    }

    #[method(public, static)]
    async fn asin(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::asin({value:?})");

        Ok(FloatingPoint(libm::asin(value.0)))
    }

    #[method(public, static)]
    async fn atan(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::atan({value:?})");

        Ok(FloatingPoint(libm::atan(value.0)))
    }

    #[method(public, static)]
    async fn cos(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::cos({value:?})");

        Ok(FloatingPoint(libm::cos(value.0)))
    }

    #[method(public, static)]
    async fn divide(_jvm: &Jvm, _context: &mut WieJvmContext, a: FloatingPoint, b: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::divide({a:?}, {b:?})");

        Ok(FloatingPoint(a.0 / b.0))
    }

    #[method(public, static)]
    async fn exp(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::exp({value:?})");

        Ok(FloatingPoint(libm::exp(value.0)))
    }

    #[method(public, static)]
    async fn log(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::log({value:?})");

        Ok(FloatingPoint(libm::log(value.0)))
    }

    #[method(public, static)]
    async fn max(_jvm: &Jvm, _context: &mut WieJvmContext, a: FloatingPoint, b: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::max({a:?}, {b:?})");

        Ok(FloatingPoint(a.0.max(b.0)))
    }

    #[method(public, static)]
    async fn min(_jvm: &Jvm, _context: &mut WieJvmContext, a: FloatingPoint, b: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::min({a:?}, {b:?})");

        Ok(FloatingPoint(a.0.min(b.0)))
    }

    #[method(public, static)]
    async fn multiply(_jvm: &Jvm, _context: &mut WieJvmContext, a: FloatingPoint, b: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::multiply({a:?}, {b:?})");

        Ok(FloatingPoint(a.0 * b.0))
    }

    #[method(name = "parseFP", public, static)]
    async fn parse_fp(_jvm: &Jvm, _context: &mut WieJvmContext, value: i64) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::parseFP({value})");

        Ok(FloatingPoint(value as f64))
    }

    #[method(name = "parseFPString", public, static)]
    async fn parse_fp_string(jvm: &Jvm, _context: &mut WieJvmContext, value: ClassInstanceRef<String>) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::parseFPString({value:?})");

        if value.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "value is null").await);
        }

        let value = JavaLangString::to_rust_string(jvm, &value).await?;
        match value.trim().parse() {
            Ok(value) => Ok(FloatingPoint(value)),
            Err(_) => Err(jvm.exception("java/lang/NumberFormatException", &value).await),
        }
    }

    #[method(public, static)]
    async fn pow(_jvm: &Jvm, _context: &mut WieJvmContext, base: FloatingPoint, exponent: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::pow({base:?}, {exponent:?})");

        Ok(FloatingPoint(libm::pow(base.0, exponent.0)))
    }

    #[method(public, static)]
    async fn round(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::round({value:?})");

        Ok(FloatingPoint(libm::floor(value.0 + 0.5)))
    }

    #[method(public, static)]
    async fn sin(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::sin({value:?})");

        Ok(FloatingPoint(libm::sin(value.0)))
    }

    #[method(public, static)]
    async fn sqrt(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::sqrt({value:?})");

        Ok(FloatingPoint(libm::sqrt(value.0)))
    }

    #[method(public, static)]
    async fn sub(_jvm: &Jvm, _context: &mut WieJvmContext, a: FloatingPoint, b: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::sub({a:?}, {b:?})");

        Ok(FloatingPoint(a.0 - b.0))
    }

    #[method(public, static)]
    async fn tan(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<FloatingPoint> {
        tracing::debug!("com.skt.m.MathFP::tan({value:?})");

        Ok(FloatingPoint(libm::tan(value.0)))
    }

    #[method(public, static)]
    async fn to_long(_jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<i64> {
        tracing::debug!("com.skt.m.MathFP::toLong({value:?})");

        Ok(value.0 as i64)
    }

    #[method(public, static)]
    async fn to_string_e(jvm: &Jvm, _context: &mut WieJvmContext, value: FloatingPoint) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("com.skt.m.MathFP::toStringE({value:?})");

        Ok(JavaLangString::from_rust_string(jvm, &format!("{:e}", value.0)).await?.into())
    }

    #[method(name = "toStringLF", public, static)]
    async fn to_string_lf(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        value: FloatingPoint,
        max_fraction_digits: i32,
    ) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("com.skt.m.MathFP::toStringLF({value:?}, {max_fraction_digits})");

        let Ok(precision) = u16::try_from(max_fraction_digits) else {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "invalid number of fraction digits")
                .await);
        };
        let digits = format!("{:.*}", precision as usize, value.0);
        // Apps pass the text of a whole number to Integer.parseInt.
        let result = if digits.contains('.') {
            digits.trim_end_matches('0').trim_end_matches('.')
        } else {
            &digits
        };

        Ok(JavaLangString::from_rust_string(jvm, result).await?.into())
    }
}

#[cfg(test)]
mod test {
    use alloc::{boxed::Box, string::String as RustString};

    use jvm::{ClassInstanceRef, JavaError, Jvm, Result as JvmResult, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::run_jvm_test;

    use crate::get_protos;

    async fn parse(jvm: &Jvm, text: &str) -> JvmResult<i64> {
        let text: ClassInstanceRef<String> = JavaLangString::from_rust_string(jvm, text).await?.into();
        jvm.invoke_static("com/skt/m/MathFP", "parseFPString", "(Ljava/lang/String;)J", (text,))
            .await
    }

    async fn to_string_lf(jvm: &Jvm, value: i64) -> JvmResult<RustString> {
        let text: ClassInstanceRef<String> = jvm
            .invoke_static("com/skt/m/MathFP", "toStringLF", "(JI)Ljava/lang/String;", (value, 2))
            .await?;
        JavaLangString::to_rust_string(jvm, &text).await
    }

    #[test]
    fn test_values_are_double_bits() {
        let result = run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            let half_turn_degrees: i64 = jvm.invoke_static("com/skt/m/MathFP", "parseFP", "(J)J", (180_i64,)).await?;
            assert_eq!(half_turn_degrees, 180_f64.to_bits() as i64);
            assert_eq!(parse(&jvm, " -2.5e1 ").await?, (-25_f64).to_bits() as i64);

            // An app's compiled code holds PI as this constant.
            let pi = 4_614_256_656_552_045_848_i64;
            assert_eq!(jvm.get_static_field::<i64>("com/skt/m/MathFP", "PI", "J").await?, pi);

            let radian: i64 = jvm.invoke_static("com/skt/m/MathFP", "divide", "(JJ)J", (pi, half_turn_degrees)).await?;
            let angle: i64 = jvm
                .invoke_static("com/skt/m/MathFP", "multiply", "(JJ)J", (parse(&jvm, "30").await?, radian))
                .await?;
            let sine: i64 = jvm.invoke_static("com/skt/m/MathFP", "sin", "(J)J", (angle,)).await?;
            let offset: i64 = jvm
                .invoke_static("com/skt/m/MathFP", "multiply", "(JJ)J", (sine, parse(&jvm, "-300").await?))
                .await?;
            let rounded: i64 = jvm.invoke_static("com/skt/m/MathFP", "round", "(J)J", (offset,)).await?;
            assert_eq!(jvm.invoke_static::<_, i64>("com/skt/m/MathFP", "toLong", "(J)J", (rounded,)).await?, -150);

            Ok(())
        });

        assert!(result.is_ok());
    }

    #[test]
    fn test_to_string_lf_drops_trailing_zeros() {
        let result = run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            assert_eq!(to_string_lf(&jvm, parse(&jvm, "123.456").await?).await?, "123.46");
            assert_eq!(to_string_lf(&jvm, parse(&jvm, "0.5").await?).await?, "0.5");
            assert_eq!(to_string_lf(&jvm, parse(&jvm, "100").await?).await?, "100");

            Ok(())
        });

        assert!(result.is_ok());
    }

    #[test]
    fn test_parse_fp_string_reports_number_format_exception() {
        let result = run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            let Err(JavaError::JavaException(exception)) = parse(&jvm, "not-a-number").await else {
                panic!("parseFPString accepted an invalid number");
            };

            assert!(jvm.is_instance(&*exception, "java/lang/NumberFormatException"));
            Ok(())
        });

        assert!(result.is_ok());
    }
}
