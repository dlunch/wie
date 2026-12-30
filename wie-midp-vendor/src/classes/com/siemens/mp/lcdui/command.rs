use jvm::{ClassInstanceRef, JavaChar, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class com.siemens.mp.lcdui.Command
#[java_class(name = "com/siemens/mp/lcdui/Command", extends = "javax/microedition/lcdui/Command", public)]
pub struct Command;

#[java_methods]
impl Command {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        command_type: i32,
        priority: i32,
        icon: JavaChar,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.lcdui.Command::<init>({this:?}, {label:?}, {command_type}, {priority}, {icon})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/Command",
            "<init>",
            "(Ljava/lang/String;II)V",
            (label, command_type, priority),
        )
        .await
    }

    #[allow(clippy::too_many_arguments)] // Java constructor signature.
    #[method(constructor, public)]
    async fn init_with_long_label(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        long_label: ClassInstanceRef<String>,
        command_type: i32,
        priority: i32,
        icon: JavaChar,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.lcdui.Command::<init>({this:?}, {label:?}, {long_label:?}, {command_type}, {priority}, {icon})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/Command",
            "<init>",
            "(Ljava/lang/String;Ljava/lang/String;II)V",
            (label, long_label, command_type, priority),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, JavaError, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::run_jvm_test;

    #[test]
    fn icon_commands_keep_midp_labels_type_and_priority() -> wie_util::Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let short = JavaLangString::from_rust_string(&jvm, "OK").await?;
            let long = JavaLangString::from_rust_string(&jvm, "Continue").await?;
            let simple = jvm
                .new_class("com/siemens/mp/lcdui/Command", "(Ljava/lang/String;IIC)V", (short.clone(), 4, 7, 42u16))
                .await?;
            let full = jvm
                .new_class(
                    "com/siemens/mp/lcdui/Command",
                    "(Ljava/lang/String;Ljava/lang/String;IIC)V",
                    (short.clone(), long, 4, 7, 42u16),
                )
                .await?;

            for (command, expected) in [(simple, None), (full, Some("Continue"))] {
                let label: ClassInstanceRef<String> = jvm
                    .invoke_virtual(&command, "javax/microedition/lcdui/Command", "getLabel", "()Ljava/lang/String;", ())
                    .await?;
                let long_label: ClassInstanceRef<String> = jvm
                    .invoke_virtual(&command, "javax/microedition/lcdui/Command", "getLongLabel", "()Ljava/lang/String;", ())
                    .await?;
                assert_eq!(JavaLangString::to_rust_string(&jvm, &label).await?, "OK");
                if let Some(expected) = expected {
                    assert_eq!(JavaLangString::to_rust_string(&jvm, &long_label).await?, expected);
                } else {
                    assert!(long_label.is_null());
                }
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&command, "javax/microedition/lcdui/Command", "getCommandType", "()I", ())
                        .await?,
                    4
                );
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&command, "javax/microedition/lcdui/Command", "getPriority", "()I", ())
                        .await?,
                    7
                );
            }

            let invalid = jvm
                .new_class("com/siemens/mp/lcdui/Command", "(Ljava/lang/String;IIC)V", (short, 0, 7, 42u16))
                .await;
            assert!(matches!(invalid, Err(JavaError::JavaException(e)) if jvm.is_instance(&*e, "java/lang/IllegalArgumentException")));
            Ok(())
        })
    }
}
