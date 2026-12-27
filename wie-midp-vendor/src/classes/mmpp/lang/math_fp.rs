use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_micro3d::fixed::Fixed;

const MAX_VALUE_INT: i32 = 524287;
const MIN_VALUE_INT: i32 = -524287;

// class mmpp.lang.MathFP
#[java_class(name = "mmpp/lang/MathFP", public, final)]
pub struct MathFP;

#[java_methods]
impl MathFP {
    #[method(public, static)]
    async fn abs(_: &Jvm, _: &mut WieJvmContext, value: i32) -> JvmResult<i32> {
        tracing::debug!("mmpp.lang.MathFP::abs({value})");

        Ok(value.wrapping_abs())
    }

    #[method(public, static)]
    async fn add(_: &Jvm, _: &mut WieJvmContext, a: i32, b: i32) -> JvmResult<i32> {
        tracing::debug!("mmpp.lang.MathFP::add({a}, {b})");

        Ok(a.wrapping_add(b))
    }

    #[method(public, static)]
    async fn multiply(jvm: &Jvm, _: &mut WieJvmContext, a: i32, b: i32) -> JvmResult<i32> {
        tracing::debug!("mmpp.lang.MathFP::multiply({a}, {b})");

        let product = Fixed(a).to_f64() * Fixed(b).to_f64();
        if product.abs() > Fixed(i32::MAX).to_f64() {
            return Err(jvm.exception("java/lang/ArithmeticException", "overflow").await);
        }

        Ok(Fixed::from_f64(product).0)
    }

    #[method(name = "parseFP", public, static)]
    async fn parse_fp(jvm: &Jvm, _: &mut WieJvmContext, value: i32) -> JvmResult<i32> {
        tracing::debug!("mmpp.lang.MathFP::parseFP({value})");

        Ok(Self::to_fixed(jvm, f64::from(value)).await?.0)
    }

    #[method(name = "parseFP", public, static)]
    async fn parse_fp_string(jvm: &Jvm, _: &mut WieJvmContext, value: ClassInstanceRef<String>) -> JvmResult<i32> {
        tracing::debug!("mmpp.lang.MathFP::parseFP({value:?})");

        let value: f64 = jvm
            .invoke_static("java/lang/Double", "parseDouble", "(Ljava/lang/String;)D", (value,))
            .await?;

        Ok(Self::to_fixed(jvm, value).await?.0)
    }

    #[method(public, static)]
    async fn to_int(_: &Jvm, _: &mut WieJvmContext, value: i32) -> JvmResult<i32> {
        tracing::debug!("mmpp.lang.MathFP::toInt({value})");

        Ok(Fixed(value).round())
    }

    async fn to_fixed(jvm: &Jvm, value: f64) -> JvmResult<Fixed> {
        if !(f64::from(MIN_VALUE_INT)..=f64::from(MAX_VALUE_INT)).contains(&value) {
            return Err(jvm.exception("java/lang/NumberFormatException", "out of the fixed point range").await);
        }

        Ok(Fixed::from_f64(value))
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{JavaError, Result as JvmResult, runtime::JavaLangString};
    use test_utils::run_jvm_test;

    const MATH_FP: &str = "mmpp/lang/MathFP";

    #[test]
    fn values_have_twelve_fraction_bits_and_round_to_nearest() {
        run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            let decimal = JavaLangString::from_rust_string(&jvm, "-1.6").await?;
            let decimal: i32 = jvm.invoke_static(MATH_FP, "parseFP", "(Ljava/lang/String;)I", (decimal,)).await?;
            assert_eq!(decimal, -6554);

            let three: i32 = jvm.invoke_static(MATH_FP, "parseFP", "(I)I", (3,)).await?;
            assert_eq!(three, 3 << 12);

            let product: i32 = jvm.invoke_static(MATH_FP, "multiply", "(II)I", (decimal, three)).await?;
            assert_eq!(product, -6554 * 3);
            assert_eq!(jvm.invoke_static::<_, i32>(MATH_FP, "toInt", "(I)I", (product,)).await?, -5);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn values_outside_the_range_throw() {
        run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            let parsed: JvmResult<i32> = jvm.invoke_static(MATH_FP, "parseFP", "(I)I", (524288,)).await;
            let Err(JavaError::JavaException(exception)) = parsed else {
                panic!("parseFP accepted a value outside the range");
            };
            assert!(jvm.is_instance(&*exception, "java/lang/NumberFormatException"));

            let product: JvmResult<i32> = jvm.invoke_static(MATH_FP, "multiply", "(II)I", (1000 << 12, 1000 << 12)).await;
            let Err(JavaError::JavaException(exception)) = product else {
                panic!("multiply returned an overflowed product");
            };
            assert!(jvm.is_instance(&*exception, "java/lang/ArithmeticException"));
            Ok(())
        })
        .unwrap();
    }
}
