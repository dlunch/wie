use std::sync::{Arc, Mutex};

use test_utils::TestPlatform;
use wie_backend::{Emulator, Event, KeyCode, Options};
use wie_gnex::GnexEmulator;

#[test]
fn key_handler_changes_the_presented_frame() {
    for gnex in [false, true] {
        let header = if gnex { 0x80 } else { 0x34 };
        let mut program = vec![0u8; header];
        program[0] = if gnex { 4 } else { 1 };
        program[1] = 4;
        let key_entry;
        if gnex {
            // GNEX main: calls ClearWhite, calls Flush, end. Key: calls ClearBlack, calls Flush, ret.
            for (clear, finish) in [(58u16, 0xff), (59, 0x86)] {
                for word in [0x92, clear, 0x92, 95, finish] {
                    program.extend(word.to_le_bytes());
                }
            }
            key_entry = header + 10;
        } else {
            // GVM main: ClearWhite, Flush, end. Key: ClearBlack, Flush, end.
            program.extend([0x55, 0x78, 0xff, 0x56, 0x78, 0xff]);
            key_entry = header + 3;
        }

        let table = program.len();
        let count = if gnex { 20 } else { 16 };
        for _ in 0..count {
            if gnex {
                program.extend([1, 0, 1, 0, 0, 0, 0, 0]);
            } else {
                program.extend([1, 1, 0, 0]);
            }
        }
        let pool = program.len();
        if gnex {
            program.resize(pool + 4 * count, 0);
        }
        let end = program.len();
        if gnex {
            for (offset, value) in [
                (0x1c, header),
                (0x28, key_entry),
                (0x48, table),
                (0x4c, pool),
                (0x50, end),
                (0x54, end),
                (0x78, end),
            ] {
                program[offset..offset + 4].copy_from_slice(&(value as u32).to_le_bytes());
            }
        } else {
            for (offset, value) in [(0x1c, header), (0x22, key_entry), (0x2c, table), (0x2e, pool), (0x30, end), (0x32, end)] {
                program[offset..offset + 2].copy_from_slice(&(value as u16).to_le_bytes());
            }
        }
        let pixels = Arc::new(Mutex::new(Vec::new()));
        let painted = pixels.clone();
        let platform = TestPlatform::with_paint_handler(move |image| painted.lock().unwrap().push(image.get_pixel(0, 0).r));
        let mut emulator = GnexEmulator::from_sgs(Box::new(platform), "key.sgs", &program, vec![], Options::default()).unwrap();
        emulator.tick().unwrap();
        assert_eq!(pixels.lock().unwrap().as_slice(), [255]);
        emulator.handle_event(Event::Keydown(KeyCode::OK));
        emulator.tick().unwrap();
        assert_eq!(pixels.lock().unwrap().as_slice(), [255, 0]);
    }
}
