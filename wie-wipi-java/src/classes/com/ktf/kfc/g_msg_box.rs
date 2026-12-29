use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

const DLG_TIMEOUT: i32 = 10;

// class com.ktf.kfc.GMsgBox
#[java_class(name = "com/ktf/kfc/GMsgBox", extends = "com/ktf/kfc/GForm", public)]
pub struct GMsgBox;

#[java_methods]
impl GMsgBox {
    #[method(constructor, public)]
    #[allow(clippy::too_many_arguments)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        message: ClassInstanceRef<String>,
        title: ClassInstanceRef<String>,
        kind: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::warn!("stub com.ktf.kfc.GMsgBox::<init>({this:?}, {message:?}, {title:?}, {kind}, {x}, {y}, {width}, {height})");
        jvm.invoke_special(&this, "com/ktf/kfc/GForm", "<init>", "(IIII)V", (x, y, width, height))
            .await
    }

    #[method(public)]
    async fn do_modal(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub com.ktf.kfc.GMsgBox::doModal({this:?})");
        Ok(DLG_TIMEOUT)
    }
}
