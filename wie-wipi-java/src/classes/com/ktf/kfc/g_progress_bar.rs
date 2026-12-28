use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.ktf.kfc.GProgressBar
#[java_class(name = "com/ktf/kfc/GProgressBar", extends = "org/kwis/msp/lwc/Component", public)]
pub struct GProgressBar {
    #[field(private)]
    _max: i32,
    #[field(private)]
    _cur_value: i32,
}

#[java_methods]
impl GProgressBar {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GProgressBar::<init>({this:?})");
        jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn set_maximum(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, max: i32) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GProgressBar::setMaximum({this:?}, {max})");
        if max < 0 {
            return Ok(false);
        }
        jvm.put_field(&this, "com/ktf/kfc/GProgressBar", "_max", "I", max).await?;
        Ok(true)
    }

    #[method(public)]
    async fn set_value(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GProgressBar::setValue({this:?}, {value})");
        let max: i32 = jvm.get_field(&this, "com/ktf/kfc/GProgressBar", "_max", "I").await?;
        if !(0..=max).contains(&value) {
            return Ok(false);
        }
        jvm.put_field(&this, "com/ktf/kfc/GProgressBar", "_cur_value", "I", value).await?;
        Ok(true)
    }
}
