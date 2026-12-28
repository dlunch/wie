use wie_backend::extract_zip;
use wie_brew::BrewEmulator;
use wie_util::Result;

#[test]
fn selects_the_applet_among_extension_modules() -> Result<()> {
    let mut files = extract_zip(include_bytes!("data/hello.zip"))?;
    let applet_mif = files["1.mif"].clone();

    // A resource file without entries, so it declares no applet.
    let mut extension_mif = Vec::new();
    for value in [17u16, 1, 1, 0] {
        extension_mif.extend(value.to_le_bytes());
    }
    for value in [32u32, 0, 32, 0, 36, 0, 36] {
        extension_mif.extend(value.to_le_bytes());
    }
    files.insert("2.mif".into(), extension_mif);
    files.insert("2/extension.mod".into(), Vec::new());
    assert!(BrewEmulator::loadable_archive(&files));
    assert_eq!(BrewEmulator::archive_title(&files).as_deref(), Some("Hello"));

    files.insert("2.mif".into(), applet_mif);
    assert!(!BrewEmulator::loadable_archive(&files));
    Ok(())
}
