use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use test_utils::{TestPlatform, TestPlatformEvent};
use wie_backend::{Emulator, Event, KeyCode, Options, extract_zip};
use wie_j2me::J2MEEmulator;

const BUNDLE: &[u8] = include_bytes!("../../tests/fixtures/wie-probe.zip");

fn tick_until(emulator: &mut dyn Emulator, phase: &str, condition: impl Fn() -> bool) {
    for _ in 0..512 {
        emulator.handle_event(Event::Redraw);
        emulator.tick().unwrap_or_else(|error| panic!("{phase}: {error:?}"));
        if condition() {
            return;
        }
    }
    panic!("MIDlet did not reach {phase}");
}

#[test]
fn jad_suite_receives_input_while_startup_is_waiting_and_exits_cleanly() {
    let frames = Arc::new(Mutex::new(Vec::new()));
    let exited = Arc::new(AtomicBool::new(false));
    let platform = TestPlatform::with_paint_handler({
        let frames = frames.clone();
        move |image| {
            let (width, height) = (image.width(), image.height());
            let pixels = [(0, 0), (width as i32 / 2, height as i32 / 2)].map(|(x, y)| {
                let pixel = image.get_pixel(x, y);
                [pixel.r, pixel.g, pixel.b]
            });
            frames.lock().unwrap().push((width, height, pixels));
        }
    })
    .on_event({
        let exited = exited.clone();
        move |event| {
            if matches!(event, TestPlatformEvent::Exit) {
                exited.store(true, Ordering::Relaxed);
            }
        }
    });

    let files = extract_zip(BUNDLE).unwrap();
    let (title, _) = J2MEEmulator::archive_metadata(&files).unwrap().unwrap();
    assert_eq!(title, "WIE Probe");
    let mut emulator = J2MEEmulator::from_archive(Box::new(platform), files, Options::default()).unwrap();
    let painted = |pixels| frames.lock().unwrap().contains(&(101, 64, pixels));

    // The texture is a relative external PNG in a scene loaded by an absolute JAR path.
    let blue = [32, 80, 160];
    let orange = [232, 96, 40];
    tick_until(&mut emulator, "textured M3G splash shown from startApp", || painted([blue, orange]));
    emulator.handle_event(Event::Keydown(KeyCode::RIGHT));
    tick_until(&mut emulator, "menu shown after the Siemens key was delivered during startup", || {
        frames
            .lock()
            .unwrap()
            .iter()
            .any(|&(width, height, [corner, _])| (width, height, corner) == (101, 64, [0x26, 0x37, 0x46]))
    });
    // Both confirmations arrive before the MIDlet closes and releases the menu.
    for _ in 0..2 {
        emulator.handle_event(Event::Keydown(KeyCode::OK));
        emulator.handle_event(Event::Keyup(KeyCode::OK));
    }
    tick_until(&mut emulator, "another game frame after selecting the menu", || {
        frames.lock().unwrap().last() == Some(&(101, 64, [blue; 2]))
    });
    emulator.handle_event(Event::Keydown(KeyCode::LEFT));
    tick_until(&mut emulator, "active game received the Siemens left key", || painted([[160, 32, 64]; 2]));
    emulator.handle_event(Event::Keydown(KeyCode::RIGHT_SOFT_KEY));
    tick_until(&mut emulator, "MIDlet requested platform exit", || exited.load(Ordering::Relaxed));
}
