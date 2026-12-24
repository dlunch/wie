use std::sync::{Arc, Mutex};

use test_utils::TestPlatform;
use wie_backend::{Emulator, Event, KeyCode, NextTick, Options, extract_zip};
use wie_brew::BrewEmulator;
use wie_util::Result;

#[test]
fn hello_applet() -> Result<()> {
    let files = extract_zip(include_bytes!("data/hello.zip"))?;
    assert_eq!(BrewEmulator::archive_title(&files).as_deref(), Some("Hello"));
    let stdout = Arc::new(Mutex::new(Vec::new()));
    let observed = stdout.clone();
    let platform = TestPlatform::with_stdout_handler(move |buf| observed.lock().unwrap().extend_from_slice(buf));
    let mut emulator = BrewEmulator::from_archive(Box::new(platform), files, Vec::new(), Options::default())?;
    emulator.handle_event(Event::Keydown(KeyCode::OK));
    emulator.handle_event(Event::Keyup(KeyCode::OK));
    while !matches!(emulator.tick()?, NextTick::Exited) {}
    assert_eq!(*stdout.lock().unwrap(), b"Hello, BREW!\n");
    Ok(())
}
