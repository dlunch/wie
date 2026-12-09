use alloc::string::ToString;

use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class mmpp.phone.Phone
#[java_class(name = "mmpp/phone/Phone", public, final)]
pub struct Phone;

#[java_methods]
impl Phone {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("mmpp.phone.Phone::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, static)]
    async fn get_property(jvm: &Jvm, context: &mut WieJvmContext, key: ClassInstanceRef<String>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("mmpp.phone.Phone::getProperty({key:?})");

        if key.is_null() {
            return Ok(None.into());
        }
        let key = JavaLangString::to_rust_string(jvm, &key).await?;
        let value = match key.as_str() {
            "MIN" => {
                let property = JavaLangString::from_rust_string(jvm, "wie.phoneNumber").await?;
                return jvm
                    .invoke_static("java/lang/System", "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", (property,))
                    .await;
            }
            "cdma.callStatus" => "false".into(),
            "phone.LCD.colorDepth" => "24".into(),
            "phone.LCD.height" => context.system().platform().screen().height().to_string(),
            "phone.LCD.width" => context.system().platform().screen().width().to_string(),
            _ => return Ok(None.into()),
        };
        Ok(JavaLangString::from_rust_string(jvm, &value).await?.into())
    }

    #[method(public, static)]
    async fn place_call(_: &Jvm, _: &mut WieJvmContext, phone_number: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::warn!("stub mmpp.phone.Phone::placeCall({phone_number:?})");

        Ok(())
    }

    #[method(name = "invokeWAPBrowser", public, static)]
    async fn invoke_wap_browser(_: &Jvm, _: &mut WieJvmContext, url: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::warn!("stub mmpp.phone.Phone::invokeWAPBrowser({url:?})");

        Ok(())
    }

    #[method(name = "getNID", public, static)]
    async fn get_nid(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::warn!("stub mmpp.phone.Phone::getNID()");

        Ok(0)
    }

    #[method(name = "getSID", public, static)]
    async fn get_sid(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::warn!("stub mmpp.phone.Phone::getSID()");

        Ok(0)
    }

    #[method(name = "getBASEID", public, static)]
    async fn get_baseid(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::warn!("stub mmpp.phone.Phone::getBASEID()");

        Ok(0)
    }

    #[method(name = "getBASELAT", public, static)]
    async fn get_baselat(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::warn!("stub mmpp.phone.Phone::getBASELAT()");

        Ok(0)
    }

    #[method(name = "getBASELONG", public, static)]
    async fn get_baselong(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::warn!("stub mmpp.phone.Phone::getBASELONG()");

        Ok(0)
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::run_jvm_test;
    use wie_util::Result;

    #[test]
    fn min_uses_the_configured_subscriber_number() -> Result<()> {
        run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            let property = JavaLangString::from_rust_string(&jvm, "wie.phoneNumber").await?;
            let number = JavaLangString::from_rust_string(&jvm, "0191234567").await?;
            let _: ClassInstanceRef<()> = jvm
                .invoke_static(
                    "java/lang/System",
                    "setProperty",
                    "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;",
                    (property, number),
                )
                .await?;
            let key = JavaLangString::from_rust_string(&jvm, "MIN").await?;
            let result: ClassInstanceRef<String> = jvm
                .invoke_static("mmpp/phone/Phone", "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", (key,))
                .await?;
            assert_eq!(JavaLangString::to_rust_string(&jvm, &result).await?, "0191234567");
            Ok(())
        })
    }
}
