use alloc::vec::Vec;

use wie_backend::{Event, KeyCode};
use wie_util::{Result, read_generic, write_generic, write_null_terminated_table};

use wipi_types::wipic::{WIPICError, WIPICWord};

use crate::{
    WIPICMethodResult,
    api::uic,
    context::WIPICContext,
    globals::{CURRENT_INPUT_MODE, INPUT_MODES_PTR, UIC_INPUT_COMPONENT},
};

// The name describes the observed LGT input buffer ABI.
pub async fn oem_ime_read_input(_context: &mut dyn WIPICContext, buffer: WIPICWord, capacity: i32) -> WIPICMethodResult<i32> {
    tracing::warn!("stub oem_ime_read_input({buffer:#x}, {capacity})");

    Err(WIPICError::NotSupported.into())
}

const INPUT_MODES: [&[u8]; 4] = [b"EN/L\0", b"EN/S\0", b"KO\0", b"N123\0"];

pub async fn get_support_mode_count(_context: &mut dyn WIPICContext) -> Result<i32> {
    tracing::debug!("MC_imGetSurpportModeCount()");
    Ok(INPUT_MODES.len() as i32)
}

pub async fn get_supported_modes(context: &mut dyn WIPICContext) -> Result<WIPICWord> {
    tracing::debug!("MC_imGetSupportedModes()");

    let modes: u32 = read_generic(context, INPUT_MODES_PTR)?;
    if modes != 0 {
        return Ok(modes);
    }

    let table_size = ((INPUT_MODES.len() + 1) * size_of::<u32>()) as u32;
    let strings_size = INPUT_MODES.iter().map(|mode| mode.len() as u32).sum::<u32>();
    let modes = context.alloc_raw(table_size + strings_size)?;
    let mut string_ptr = modes + table_size;
    let mut pointers = [0; INPUT_MODES.len()];
    for (pointer, mode) in pointers.iter_mut().zip(INPUT_MODES) {
        *pointer = string_ptr;
        context.write_bytes(string_ptr, mode)?;
        string_ptr += mode.len() as u32;
    }
    write_null_terminated_table(context, modes, &pointers)?;
    write_generic(context, INPUT_MODES_PTR, modes)?;
    Ok(modes)
}

pub async fn set_current_mode(context: &mut dyn WIPICContext, mode: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_imSetCurrentMode({mode})");

    if !(0..INPUT_MODES.len() as i32).contains(&mode) {
        return Ok(0);
    }

    write_generic(context, CURRENT_INPUT_MODE, mode)?;
    Ok(1)
}

pub async fn get_current_mode(context: &mut dyn WIPICContext) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_imGetCurrentMode()");

    Ok(read_generic(context, CURRENT_INPUT_MODE)?)
}

pub async fn handle_input(
    context: &mut dyn WIPICContext,
    key: WIPICWord,
    event_type: i32,
    ptr_committed: WIPICWord,
    ptr_committed_size: WIPICWord,
    ptr_composing: WIPICWord,
    ptr_composing_size: WIPICWord,
) -> Result<i32> {
    tracing::debug!(
        "MC_imHandleInput({key:#x}, {event_type}, {ptr_committed:#x}, {ptr_committed_size:#x}, {ptr_composing:#x}, {ptr_composing_size:#x})"
    );

    write_generic(context, ptr_committed_size, 0i32)?;
    write_generic(context, ptr_composing_size, 0i32)?;
    let component: u32 = read_generic(context, UIC_INPUT_COMPONENT)?;
    if component != 0 {
        if component != u32::MAX {
            write_generic(context, UIC_INPUT_COMPONENT, 0u32)?;
            uic::edit_text(context, component).await?;
        }
        return Ok(0);
    }
    // This key only prompts the application to request the next character.
    const TEXT_INPUT_KEY: KeyCode = KeyCode::NUM2;

    // KTF and LGT deliver presses as 2 and 502. Host edits leave no composing character to flush.
    if !matches!(event_type, 2 | 502) || !matches!(u8::try_from(key), Ok(b'#' | b'*' | b'0'..=b'9')) {
        return Ok(0);
    }

    let Some(mut text) = context.system().dispatched_text().take() else {
        return Ok(0);
    };
    if text.is_empty() {
        let Some(input) = context.system().platform().text_input("").await else {
            return Ok(0);
        };
        text = input;
    }
    let mut committed = false;
    let mut utf8 = [0; 4];
    for (offset, character) in text.char_indices().filter(|&(_, ch)| ch != '\0') {
        let (bytes, _, unmappable) = encoding_rs::EUC_KR.encode(character.encode_utf8(&mut utf8));
        if unmappable {
            continue;
        }
        if committed {
            context.system().event_queue().push(Event::TextInput {
                key: TEXT_INPUT_KEY,
                text: text[offset..].into(),
            });
            break;
        }
        context.write_bytes(ptr_committed, &bytes)?;
        write_generic(context, ptr_committed_size, bytes.len() as i32)?;
        committed = true;
    }
    Ok(i32::from(committed))
}

pub fn encode_input(text: &str, capacity: usize) -> Vec<u8> {
    let mut committed = Vec::new();
    let mut utf8 = [0; 4];
    for character in text.chars().filter(|&character| character != '\0') {
        let (encoded, _, unmappable) = encoding_rs::EUC_KR.encode(character.encode_utf8(&mut utf8));
        if unmappable {
            continue;
        }
        if committed.len() + encoded.len() > capacity {
            break;
        }
        committed.extend_from_slice(&encoded);
    }
    committed
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, string::String};

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, Event, KeyCode, System};
    use wie_util::{Result, read_generic, read_null_terminated_string_bytes, read_null_terminated_table, write_generic};

    use crate::test_context::{TestContext, guest_result};

    use super::{get_current_mode, get_support_mode_count, get_supported_modes, handle_input, set_current_mode};

    #[futures_test::test]
    async fn input_mode_queries_reuse_valid_guest_strings() -> Result<()> {
        let mut context = TestContext::new();
        let count = get_support_mode_count(&mut context).await?;
        let modes = get_supported_modes(&mut context).await?;
        let pointers = read_null_terminated_table(&context, modes)?;
        let expected = [b"EN/L".as_slice(), b"EN/S", b"KO", b"N123"];
        assert_eq!(count, expected.len() as i32);
        assert_eq!(pointers.len(), expected.len());
        for (pointer, name) in pointers.into_iter().zip(expected) {
            assert_eq!(read_null_terminated_string_bytes(&context, pointer)?, name);
        }
        assert_eq!(get_supported_modes(&mut context).await?, modes);
        Ok(())
    }

    #[futures_test::test]
    async fn current_input_mode_is_selected_by_index_and_isolated_to_each_guest() -> Result<()> {
        let mut first = TestContext::new();
        let mut second = TestContext::new();
        let count = get_support_mode_count(&mut first).await?;

        assert_eq!(guest_result(set_current_mode(&mut first, count - 1).await), Ok(1));
        assert_eq!(guest_result(get_current_mode(&mut first).await), Ok(count - 1));
        assert_eq!(guest_result(get_current_mode(&mut second).await), Ok(0));
        for invalid in [-1, count] {
            assert_eq!(guest_result(set_current_mode(&mut first, invalid).await), Ok(0));
            assert_eq!(guest_result(get_current_mode(&mut first).await), Ok(count - 1));
        }
        Ok(())
    }

    #[futures_test::test]
    async fn typing_commits_one_character_per_press() -> Result<()> {
        let platform = TestPlatform::new().with_text_input("😀가a");
        let system = System::new(Box::new(platform), "test-pid", "test-aid", DefaultTaskRunner);
        let mut context = TestContext::with_system(system.clone());
        for (key, event, expected) in [
            (b'1', 502, b"".as_slice()), // The app probes the input method before any key press.
            (b'5', 2, b"\xb0\xa1"),
            (b'2', 502, b"a"),
            (b'2', 3, b""),
            (b'2', 4, b""),
            (0x9d, 2, b""), // MH_IMA_FLUSH
            (0xf0, 2, b""), // MH_KEY_CLEAR
        ] {
            if key == b'5' {
                *system.dispatched_text() = Some(String::new());
            }
            write_generic(&mut context, 0x1000, [0xccccccccu32, 0, 0xcccccccc, 1])?;
            let handled = handle_input(&mut context, key.into(), event, 0x1000, 0x1004, 0x1008, 0x100c).await?;
            assert_eq!(handled, i32::from(!expected.is_empty()));
            let bytes: [u8; 4] = read_generic(&context, 0x1000)?;
            assert_eq!(&bytes[..expected.len()], expected);
            assert_eq!(bytes[expected.len()], 0xcc);
            assert_eq!(read_generic::<[u32; 3], _>(&context, 0x1004)?, [expected.len() as u32, 0xcccccccc, 0]);
            if key == b'5' {
                let Some(Event::TextInput { key: KeyCode::NUM2, text }) = system.event_queue().pop() else {
                    panic!("expected a text continuation");
                };
                assert_eq!(text, "a");
                *system.dispatched_text() = Some(text);
            }
        }
        assert!(system.event_queue().pop().is_none());
        Ok(())
    }
}
