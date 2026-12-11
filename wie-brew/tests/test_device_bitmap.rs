use std::sync::{Arc, Mutex};

use test_utils::TestPlatform;
use wie_backend::{Emulator, NextTick, Options, extract_zip};
use wie_brew::BrewEmulator;
use wie_util::Result;

#[test]
fn device_bitmap_pixels_are_painted_on_update() -> Result<()> {
    let files = extract_zip(include_bytes!("data/device_bitmap.zip"))?;
    let pixels = Arc::new(Mutex::new(Vec::new()));
    let painted = pixels.clone();
    let platform = TestPlatform::with_paint_handler(move |image| {
        let color = image.get_pixel(0, 0);
        painted.lock().unwrap().push((color.r, color.g, color.b));
    });
    let mut emulator = BrewEmulator::from_archive(Box::new(platform), files, Vec::new(), Options::default())?;
    while !matches!(emulator.tick()?, NextTick::Idle) {}
    assert_eq!(pixels.lock().unwrap().as_slice(), [(255, 0, 0)]);
    Ok(())
}
