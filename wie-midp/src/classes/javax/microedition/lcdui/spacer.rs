use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

const CLASS: &str = "javax/microedition/lcdui/Spacer";
const ITEM: &str = "javax/microedition/lcdui/Item";

#[java_class(name = "javax/microedition/lcdui/Spacer", extends = "javax/microedition/lcdui/Item", public)]
pub struct Spacer {
    #[field(private)]
    width: i32,
    #[field(private)]
    height: i32,
}

#[java_methods]
impl Spacer {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32, height: i32) -> JvmResult<()> {
        let _: () = jvm.invoke_special(&this, ITEM, "<init>", "()V", ()).await?;
        Self::set_minimum_size(jvm, context, this, width, height).await
    }

    #[method(public)]
    async fn set_minimum_size(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, width: i32, height: i32) -> JvmResult<()> {
        if width < 0 || height < 0 {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "Spacer dimensions are negative")
                .await);
        }
        jvm.put_field(&mut this, CLASS, "width", "I", width).await?;
        jvm.put_field(&mut this, CLASS, "height", "I", height).await?;
        jvm.invoke_virtual(&this, ITEM, "invalidate", "(Z)V", (true,)).await
    }

    #[method]
    async fn minimum_content_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        jvm.get_field(&this, CLASS, "width", "I").await
    }

    #[method]
    async fn minimum_content_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        jvm.get_field(&this, CLASS, "height", "I").await
    }

    #[method]
    async fn preferred_content_width(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        Self::minimum_content_width(jvm, context, this).await
    }

    #[method]
    async fn preferred_content_height(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, _: i32) -> JvmResult<i32> {
        Self::minimum_content_height(jvm, context, this).await
    }
}
