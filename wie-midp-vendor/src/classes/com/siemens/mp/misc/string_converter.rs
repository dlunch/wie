use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// 3GPP TS 23.038, section 6.2.1. The escape slot is reserved for the extension table.
const GSM_ALPHABET: &str = concat!(
    "@£$¥èéùìòÇ\nØø\rÅå",
    "Δ_ΦΓΛΩΠΨΣΘΞ\0ÆæßÉ",
    " !\"#¤%&'()*+,-./",
    "0123456789:;<=>?",
    "¡ABCDEFGHIJKLMNO",
    "PQRSTUVWXYZÄÖÑÜ§",
    "¿abcdefghijklmno",
    "pqrstuvwxyzäöñüà",
);
const GSM_ESCAPE: i8 = 0x1b;

// class com.siemens.mp.misc.StringConverter
#[java_class(name = "com/siemens/mp/misc/StringConverter", public)]
pub struct StringConverter;

#[java_methods]
impl StringConverter {
    #[method(name = "Unicode2GSM", public, static)]
    async fn unicode_to_gsm(jvm: &Jvm, _: &mut WieJvmContext, text: ClassInstanceRef<String>) -> JvmResult<ClassInstanceRef<Array<i8>>> {
        tracing::debug!("com.siemens.mp.misc.StringConverter::Unicode2GSM({text:?})");

        let text = JavaLangString::to_rust_string(jvm, &text).await?;
        let mut bytes = Vec::with_capacity(text.len());
        for character in text.chars() {
            let extension = match character {
                '\u{000c}' => Some(0x0a),
                '^' => Some(0x14),
                '{' => Some(0x28),
                '}' => Some(0x29),
                '\\' => Some(0x2f),
                '[' => Some(0x3c),
                '~' => Some(0x3d),
                ']' => Some(0x3e),
                '|' => Some(0x40),
                '€' => Some(0x65),
                _ => None,
            };
            if let Some(extension) = extension {
                bytes.extend([GSM_ESCAPE, extension]);
            } else {
                let value = GSM_ALPHABET.chars().position(|entry| entry == character && entry != '\0');
                bytes.push(value.map_or(b'?' as i8, |value| value as i8));
            }
        }
        let mut result = jvm.instantiate_array("B", bytes.len()).await?;
        jvm.store_array(&mut result, 0, bytes).await?;
        Ok(result.into())
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{Array, ClassInstanceRef, runtime::JavaLangString};
    use test_utils::run_jvm_test;

    #[test]
    fn encodes_gsm_default_and_extension_characters() {
        run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            let text = JavaLangString::from_rust_string(&jvm, "@Aé{}€한").await?;
            let bytes: ClassInstanceRef<Array<i8>> = jvm
                .invoke_static("com/siemens/mp/misc/StringConverter", "Unicode2GSM", "(Ljava/lang/String;)[B", (text,))
                .await?;
            let length = jvm.array_length(&bytes).await?;
            assert_eq!(
                jvm.load_array::<i8>(&bytes, 0, length).await?,
                [0, 0x41, 5, 0x1b, 0x28, 0x1b, 0x29, 0x1b, 0x65, 0x3f]
            );

            Ok(())
        })
        .unwrap();
    }
}
