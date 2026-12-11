use std::sync::{Arc, Mutex};

use test_utils::TestPlatform;
use wie_backend::{Emulator, NextTick, Options, extract_zip};
use wie_brew::BrewEmulator;
use wie_util::Result;

#[test]
fn filled_rectangle_is_drawn_to_screen_bitmap() -> Result<()> {
    let files = extract_zip(include_bytes!("data/graphics.zip"))?;
    let pixels = Arc::new(Mutex::new(Vec::new()));
    let painted = pixels.clone();
    let platform = TestPlatform::with_paint_handler(move |image| {
        let (outline, interior) = (image.get_pixel(0, 0), image.get_pixel(1, 1));
        painted
            .lock()
            .unwrap()
            .push([(outline.r, outline.g, outline.b), (interior.r, interior.g, interior.b)]);
    });
    let mut emulator = BrewEmulator::from_archive(Box::new(platform), files, Vec::new(), Options::default())?;
    while !matches!(emulator.tick()?, NextTick::Idle) {}
    assert_eq!(pixels.lock().unwrap().as_slice(), [[(0, 255, 0), (255, 0, 0)]]);
    Ok(())
}
