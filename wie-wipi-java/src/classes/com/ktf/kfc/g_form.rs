use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.ktf.kfc.GForm
#[java_class(name = "com/ktf/kfc/GForm", extends = "org/kwis/msp/lwc/ShellComponent", public)]
pub struct GForm {
    #[field(private)]
    formID: i32,
}

#[java_methods]
impl GForm {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::<init>({this:?}, {x}, {y}, {width}, {height})");
        jvm.invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "(IIII)V", (x, y, width, height))
            .await
    }

    #[method(constructor, public)]
    async fn init_with_id(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, id: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::<init>({this:?}, {id})");
        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, "com/ktf/kfc/GForm", "formID", "I", id).await
    }

    #[method(public, final, name = "getFormID")]
    async fn get_form_id(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.GForm::getFormID({this:?})");
        jvm.get_field(&this, "com/ktf/kfc/GForm", "formID", "I").await
    }

    #[method(public, final, name = "setFormID")]
    async fn set_form_id(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, id: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::setFormID({this:?}, {id})");
        jvm.put_field(&mut this, "com/ktf/kfc/GForm", "formID", "I", id).await
    }
}
