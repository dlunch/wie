use std::sync::{Arc, Mutex};

use test_utils::{TestPlatform, TestPlatformEvent};
use wie_backend::{Emulator, Event, KeyCode, NextTick, Options, extract_zip};
use wie_brew::BrewEmulator;
use wie_util::Result;

#[test]
fn hello_applet() -> Result<()> {
    let files = extract_zip(include_bytes!("data/hello.zip"))?;
    assert_eq!(BrewEmulator::archive_title(&files).as_deref(), Some("Hello"));
    let events = Arc::new(Mutex::new(Vec::new()));
    let observed = events.clone();
    let platform = TestPlatform::with_event_handler(move |event| observed.lock().unwrap().push(event));
    let mut emulator = BrewEmulator::from_archive(Box::new(platform), files, Vec::new(), Options::default())?;
    emulator.handle_event(Event::Keydown(KeyCode::OK));
    emulator.handle_event(Event::Keyup(KeyCode::OK));
    while !matches!(emulator.tick()?, NextTick::Idle) {}
    let events = events.lock().unwrap();
    assert!(matches!(&events[..], [TestPlatformEvent::Stdout(message), TestPlatformEvent::Exit] if message == b"Hello, BREW!\n"));
    Ok(())
}
