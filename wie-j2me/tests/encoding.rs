use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use test_utils::{TestPlatform, TestPlatformEvent};
use wie_backend::{Emulator, J2meEncoding, NextTick, Options};
use wie_j2me::{J2MEEmulator, J2MESuite};
use wie_util::Result;

#[test]
fn configured_encoding_reaches_midlet() -> Result<()> {
    let exited = Arc::new(AtomicBool::new(false));
    let observed = exited.clone();
    let platform = TestPlatform::with_event_handler(move |event| {
        if matches!(event, TestPlatformEvent::Exit) {
            observed.store(true, Ordering::Relaxed);
        }
    });
    let suite = J2MESuite::from_jar("encoding-probe.jar".into(), include_bytes!("data/encoding-probe.jar").to_vec())?;
    let options = Options {
        j2me_encoding: Some(J2meEncoding::Iso8859_1),
        ..Default::default()
    };
    let mut emulator = J2MEEmulator::new(Box::new(platform), suite, options)?;

    while !exited.load(Ordering::Relaxed) && matches!(emulator.tick()?, NextTick::Ready) {}
    assert!(exited.load(Ordering::Relaxed));
    Ok(())
}
