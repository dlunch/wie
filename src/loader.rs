use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
};

use serde::Deserialize;
use zip::{ZipWriter, write::SimpleFileOptions};

use wie_backend::{Emulator, J2meKeypad, Options, Platform, extract_zip};
use wie_brew::BrewEmulator;
use wie_gnex::GnexEmulator;
use wie_j2me::{J2MEEmulator, J2MESuite};
use wie_ktf::KtfEmulator;
use wie_lgt::LgtEmulator;
use wie_skt::{SktEmulator, SktNativeArchive, SktNativeEmulator};

pub struct AppMetadata {
    pub id: String,
    pub title: String,
    pub icon: Option<Vec<u8>>,
}

pub enum FileType {
    Ktf,
    Lgt,
    Skt,
    SktNative,
    J2me,
    Brew,
    Gnex,
}

impl FileType {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Ktf => "ktf",
            Self::Lgt => "lgt",
            Self::Skt | Self::SktNative => "skt",
            Self::J2me => "j2me",
            Self::Brew => "brew",
            Self::Gnex => "gnex",
        }
    }
}

fn extract_app_archive(bytes: &[u8]) -> anyhow::Result<BTreeMap<String, Vec<u8>>> {
    let files = extract_zip(bytes)?;
    if KtfEmulator::loadable_archive(&files) || LgtEmulator::loadable_archive(&files) {
        return Ok(files);
    }

    let Some((directory, _)) = files.keys().next().and_then(|name| name.split_once('/')) else {
        return Ok(files);
    };
    let prefix = format!("{directory}/");
    if directory.is_empty() || !files.keys().all(|name| name.starts_with(&prefix)) {
        return Ok(files);
    }

    let stripped = files
        .into_iter()
        .map(|(mut name, data)| {
            name.drain(..prefix.len());
            (name, data)
        })
        .collect();
    if KtfEmulator::loadable_archive(&stripped) || LgtEmulator::loadable_archive(&stripped) {
        return Ok(stripped);
    }

    Ok(stripped
        .into_iter()
        .map(|(mut name, data)| {
            name.insert_str(0, &prefix);
            (name, data)
        })
        .collect())
}

pub fn determine_file_type(filename: &str, bytes: &[u8]) -> anyhow::Result<FileType> {
    let filename = filename.to_ascii_lowercase();
    if filename.ends_with(".zip") {
        let files = extract_app_archive(bytes)?;
        let has_jar = files.keys().any(|name| name.to_ascii_lowercase().ends_with(".jar"));
        if has_jar && KtfEmulator::loadable_archive(&files) {
            KtfEmulator::validate_archive(&files)?;
            Ok(FileType::Ktf)
        } else if has_jar && LgtEmulator::loadable_archive(&files) {
            Ok(FileType::Lgt)
        } else if has_jar && SktEmulator::loadable_archive(&files) {
            Ok(FileType::Skt)
        } else if J2MESuite::loadable_archive(&files) {
            Ok(FileType::J2me)
        } else if BrewEmulator::loadable_archive(&files) {
            Ok(FileType::Brew)
        } else if !has_jar && GnexEmulator::loadable_archive(&files) {
            Ok(FileType::Gnex)
        } else if !has_jar && files.keys().any(|path| path.ends_with(".daf")) {
            SktNativeArchive::parse(&files)?;
            Ok(FileType::SktNative)
        } else if !has_jar {
            anyhow::bail!("Archive does not contain a JAR file");
        } else {
            anyhow::bail!("Unknown archive format");
        }
    } else if filename.ends_with(".jar") {
        if KtfEmulator::loadable_jar(bytes) {
            KtfEmulator::validate_jar(bytes)?;
            Ok(FileType::Ktf)
        } else if LgtEmulator::loadable_jar(bytes) {
            Ok(FileType::Lgt)
        } else if SktEmulator::loadable_jar(bytes) {
            Ok(FileType::Skt)
        } else {
            extract_zip(bytes)?;
            Ok(FileType::J2me)
        }
    } else if filename.ends_with(".sgs") {
        GnexEmulator::sgs_title(&filename, bytes)?;
        Ok(FileType::Gnex)
    } else {
        anyhow::bail!("Unknown file format");
    }
}

pub fn extract_app_metadata(filename: &str, bytes: &[u8], file_type: FileType) -> anyhow::Result<AppMetadata> {
    let filename = filename.rsplit(['/', '\\']).next().unwrap();
    let lowercase_filename = filename.to_ascii_lowercase();
    let metadata = match file_type {
        FileType::Ktf if lowercase_filename.ends_with(".zip") => {
            let files = extract_app_archive(bytes)?;
            KtfEmulator::archive_id(&files)
                .zip(KtfEmulator::archive_title(&files))
                .map(|(id, title)| (id, title, KtfEmulator::archive_icon(&files)))
        }
        FileType::Lgt if lowercase_filename.ends_with(".zip") => {
            let files = extract_app_archive(bytes)?;
            LgtEmulator::archive_id(&files)
                .zip(LgtEmulator::archive_title(&files))
                .map(|(id, title)| (id, title, LgtEmulator::archive_icon(&files)))
        }
        FileType::Skt if lowercase_filename.ends_with(".zip") => {
            let files = extract_zip(bytes)?;
            SktEmulator::archive_id(&files)
                .zip(SktEmulator::archive_title(&files))
                .map(|(id, title)| (id, title, SktEmulator::archive_icon(&files)))
        }
        FileType::SktNative => {
            let files = extract_zip(bytes)?;
            let archive = SktNativeArchive::parse(&files)?;
            let title = archive.title.map_or_else(
                || filename.rsplit_once('.').map_or(filename, |(stem, _)| stem).to_owned(),
                |title| title.into_owned(),
            );
            Some((archive.pid.to_owned(), title, archive.icon.map(<[u8]>::to_vec)))
        }
        FileType::J2me if lowercase_filename.ends_with(".zip") => {
            let files = extract_zip(bytes)?;
            J2MESuite::archive_title(&files).map(|title| (title.clone(), title, J2MESuite::archive_icon(&files)))
        }
        FileType::J2me => J2MESuite::jar_metadata(bytes)?.map(|(title, icon)| (title.clone(), title, icon)),
        FileType::Brew => {
            let files = extract_zip(bytes)?;
            BrewEmulator::archive_id(&files)
                .zip(BrewEmulator::archive_title(&files))
                .map(|(id, title)| (id, title, BrewEmulator::archive_icon(&files)))
        }
        FileType::Gnex if lowercase_filename.ends_with(".zip") => {
            let files = extract_zip(bytes)?;
            GnexEmulator::archive_id(&files)
                .zip(GnexEmulator::archive_title(&files))
                .map(|(id, title)| (id, title, None))
        }
        FileType::Gnex => Some((GnexEmulator::sgs_id(filename).into(), GnexEmulator::sgs_title(filename, bytes)?, None)),
        _ => {
            let id = &filename[..filename.len() - 4];
            J2MESuite::jar_metadata(bytes)?.map(|(title, icon)| (id.to_owned(), title, icon))
        }
    };
    let (id, title, icon) = metadata.ok_or_else(|| anyhow::anyhow!("App metadata does not contain an ID, title or entry point"))?;
    Ok(AppMetadata { id, title, icon })
}

const APPS_TOML: &str = include_str!("../data/apps.toml");

#[derive(Deserialize)]
struct Apps {
    app: Vec<App>,
    j2me: Vec<J2meFilter>,
}

#[derive(Deserialize)]
struct App {
    pid: String,
    phone_number: Option<String>,
    screen_size: Option<(u32, u32)>,
}

// Applies to every suite whose descriptor satisfies all the conditions the entry sets.
#[derive(Deserialize)]
struct J2meFilter {
    name: Option<String>,
    vendor: Option<String>,
    version: Option<String>,
    description: Option<String>,
    jar_url_contains: Option<String>,
    screen_size: Option<(u32, u32)>,
    encoding: Option<String>,
    keypad: Option<J2meKeypad>,
}

fn app_options(pid: &str, mut options: Options) -> Options {
    let apps: Apps = toml::from_str(APPS_TOML).expect("parse data/apps.toml");
    if let Some(app) = apps.app.into_iter().find(|app| app.pid == pid) {
        options.phone_number = options.phone_number.or(app.phone_number);
        options.screen_size = options.screen_size.or(app.screen_size);
    }
    options
}

fn j2me_options(suite: &J2MESuite, mut options: Options) -> Options {
    let apps: Apps = toml::from_str(APPS_TOML).expect("parse data/apps.toml");
    let name = suite.property("MIDlet-Name");
    let vendor = suite.property("MIDlet-Vendor");
    let version = suite.property("MIDlet-Version");
    let description = suite.property("MIDlet-Description");
    let jar_url = suite.property("MIDlet-Jar-URL");
    // Earlier entries take precedence over later ones.
    for filter in apps.j2me {
        let matches = filter.name.as_deref().is_none_or(|expected| name == Some(expected))
            && filter.vendor.as_deref().is_none_or(|expected| vendor == Some(expected))
            && filter.version.as_deref().is_none_or(|expected| version == Some(expected))
            && filter.description.as_deref().is_none_or(|expected| description == Some(expected))
            && filter
                .jar_url_contains
                .as_deref()
                .is_none_or(|part| jar_url.is_some_and(|url| url.contains(part)));
        if !matches {
            continue;
        }
        options.screen_size = options.screen_size.or(filter.screen_size);
        options.j2me_encoding = options.j2me_encoding.or(filter.encoding);
        options.j2me_keypad = options.j2me_keypad.or(filter.keypad);
    }
    options
}

pub fn load_j2me(platform: Box<dyn Platform>, suite: J2MESuite, options: Options) -> anyhow::Result<Box<dyn Emulator>> {
    let options = j2me_options(&suite, options);
    Ok(Box::new(J2MEEmulator::new(platform, suite, options)?))
}

pub fn validate_additional_archive(app_filename: &str, bytes: &[u8]) -> anyhow::Result<()> {
    anyhow::ensure!(
        app_filename.to_ascii_lowercase().ends_with(".zip"),
        "Additional data requires a ZIP app archive"
    );
    extract_zip(bytes)?;
    Ok(())
}

/// Packs a JAD and its JAR into one MIDlet suite archive, so both are kept as a single app.
pub fn pack_j2me_suite(jad_filename: &str, jad: &[u8], jar_filename: &str, jar: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (filename, bytes) in [(jad_filename, jad), (jar_filename, jar)] {
        writer.start_file(filename, SimpleFileOptions::default())?;
        writer.write_all(bytes)?;
    }
    Ok(writer.finish()?.into_inner())
}

pub fn load_emulator(
    filename: &str,
    bytes: Vec<u8>,
    additional_archives: Vec<Vec<u8>>,
    platform: Box<dyn Platform>,
    mut options: Options,
) -> anyhow::Result<Box<dyn Emulator>> {
    let filename = filename.rsplit(['/', '\\']).next().unwrap();
    let lowercase_filename = filename.to_ascii_lowercase();
    let file_type = determine_file_type(filename, &bytes)?;
    let files = lowercase_filename.ends_with(".zip").then(|| extract_app_archive(&bytes)).transpose()?;
    let additional_archives = additional_archives
        .iter()
        .map(|archive| extract_zip(archive))
        .collect::<Result<Vec<_>, _>>()?;
    let pid = files.as_ref().and_then(|files| match file_type {
        FileType::Ktf => KtfEmulator::archive_id(files),
        FileType::Lgt => LgtEmulator::archive_id(files),
        FileType::Skt => SktEmulator::archive_id(files),
        FileType::SktNative => SktNativeArchive::parse(files).ok().map(|archive| archive.pid.to_owned()),
        FileType::J2me => None,
        FileType::Brew => BrewEmulator::archive_id(files),
        FileType::Gnex => GnexEmulator::archive_id(files),
    });
    if let Some(pid) = pid {
        options = app_options(&pid, options);
    }
    Ok(match (file_type, files) {
        (FileType::Ktf, Some(files)) => Box::new(KtfEmulator::from_archive(platform, files, additional_archives, options)?),
        (FileType::Lgt, Some(files)) => Box::new(LgtEmulator::from_archive(platform, files, additional_archives, options)?),
        (FileType::Skt, Some(files)) => Box::new(SktEmulator::from_archive(platform, files, additional_archives, options)?),
        (FileType::SktNative, Some(files)) => Box::new(SktNativeEmulator::from_archive(platform, files, additional_archives, options)?),
        (FileType::SktNative, None) => anyhow::bail!("SKT DAF apps require a ZIP archive"),
        (FileType::Ktf, None) => {
            let id = &filename[..filename.len() - 4];
            Box::new(KtfEmulator::from_jar(platform, filename, bytes, id, id, options)?)
        }
        (FileType::Lgt, None) => {
            let id = &filename[..filename.len() - 4];
            Box::new(LgtEmulator::from_jar(platform, filename, bytes, id, id, None, options)?)
        }
        (FileType::Skt, None) => {
            let id = &filename[..filename.len() - 4];
            Box::new(SktEmulator::from_jar(platform, filename, bytes, id, options)?)
        }
        (FileType::J2me, Some(files)) => load_j2me(platform, J2MESuite::from_archive(files)?, options)?,
        (FileType::J2me, None) => load_j2me(platform, J2MESuite::from_jar(filename.to_owned(), bytes)?, options)?,
        (FileType::Brew, Some(files)) => Box::new(BrewEmulator::from_archive(platform, files, additional_archives, options)?),
        (FileType::Brew, None) => anyhow::bail!("BREW apps require a ZIP archive"),
        (FileType::Gnex, Some(files)) => Box::new(GnexEmulator::from_archive(platform, files, additional_archives, options)?),
        (FileType::Gnex, None) => Box::new(GnexEmulator::from_sgs(platform, filename, &bytes, additional_archives, options)?),
    })
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        io::{Cursor, Write},
    };

    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::{
        FileType, J2MESuite, J2meKeypad, Options, SktEmulator, app_options, determine_file_type, extract_app_metadata, j2me_options, pack_j2me_suite,
    };

    #[test]
    fn wrapped_lgt_package_imports_with_its_icon() -> anyhow::Result<()> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (path, data) in [
            ("package/app_info", b"Name: Example\nPID:PD000001\nAID:00000001\n".as_slice()),
            ("package/00000001.jar", b""),
            ("package/big.png", &[1, 2, 3]),
        ] {
            writer.start_file(path, SimpleFileOptions::default())?;
            writer.write_all(data)?;
        }
        let bytes = writer.finish()?.into_inner();
        let file_type = determine_file_type("app.zip", &bytes)?;
        assert!(matches!(file_type, FileType::Lgt));
        let metadata = extract_app_metadata("app.zip", &bytes, file_type)?;
        assert_eq!(metadata.id, "PD000001");
        assert_eq!(metadata.title, "Example");
        assert_eq!(metadata.icon, Some(vec![1, 2, 3]));
        Ok(())
    }

    #[test]
    fn imports_native_skt_metadata_with_and_without_registration() -> anyhow::Result<()> {
        let mut descriptor = vec![0; 20]; // Format flags and fixed descriptor header.
        for field in [b"".as_slice(), b"application/x-wipi-app", b"daf", b"1.0.0"] {
            descriptor.extend_from_slice(&(field.len() as u32).to_le_bytes());
            descriptor.extend_from_slice(field);
        }
        descriptor.extend_from_slice(&[0; 12]);
        for field in [b"".as_slice(), b"http://example.org/ID12345678.smf?PT=/wipic/"] {
            descriptor.extend_from_slice(&(field.len() as u32).to_le_bytes());
            descriptor.extend_from_slice(field);
        }
        let registry = b"\x01\0\0\0\x1b\0\0\0\0\0\0\0\x07\0\0\0CONTENT\x0a\0\0\0CID00SID01\x16\0\0\0application/x-wipi-app\0\0\0\0\x01\0\0\0\x04\0\0\0\xb0\xa1\xb3\xaa";
        for registered in [true, false] {
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            for (path, data) in [
                ("package/0000000001.daf", b"".as_slice()),
                ("package/0000000001.mod", &descriptor),
                ("package/0000000001.wmr", b"\xad\xde\xce\xfa\x0a\0\0\0\0\0\0\0\x02\0\0\0BM"),
            ] {
                writer.start_file(path, SimpleFileOptions::default())?;
                writer.write_all(data)?;
            }
            if registered {
                writer.start_file("package/registry.dat", SimpleFileOptions::default())?;
                writer.write_all(registry)?;
            }
            let bytes = writer.finish()?.into_inner();
            let file_type = determine_file_type("Download.zip", &bytes)?;
            assert!(matches!(file_type, FileType::SktNative));
            let metadata = extract_app_metadata("Download.zip", &bytes, file_type)?;
            assert_eq!(metadata.id, if registered { "CID00SID01" } else { "ID12345678" });
            assert_eq!(metadata.title, if registered { "가나" } else { "Download" });
            assert_eq!(metadata.icon.as_deref(), Some(b"BM".as_slice()));
        }
        Ok(())
    }

    #[test]
    fn packed_suite_imports_with_jad_attributes() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default()).unwrap();
        writer.write_all(b"MIDlet-Name: Manifest name\nMIDlet-1: Game, , example.Main\n").unwrap();
        let jar = writer.finish().unwrap().into_inner();
        let archive = pack_j2me_suite("game.jad", b"MIDlet-1: Descriptor name, , example.Main\n", "game.jar", &jar).unwrap();

        let file_type = determine_file_type("game.zip", &archive).unwrap();
        assert!(matches!(file_type, FileType::J2me));
        assert_eq!(extract_app_metadata("game.zip", &archive, file_type).unwrap().title, "Descriptor name");
    }

    #[test]
    fn siemens_settings_match_the_handset_release() {
        let suite = |name, vendor, version, description| {
            let jad = format!(
                "MIDlet-Name: {name}\nMIDlet-Vendor: {vendor}\nMIDlet-Version: {version}\nMIDlet-Description: {description}\nMIDlet-1: Game, , example.Main\n"
            );
            J2MESuite::from_jad_jar(jad.as_bytes(), "game.jar".into(), Vec::new())
        };
        let vendor = "www.handy-games.com GmbH";
        let advanced = suite("StackAttackAdvanced", vendor, "1.0", "");
        let lg3 = suite("SuperStackAttack", vendor, "2.4", "LG3");
        for game in [&advanced, &lg3] {
            let options = j2me_options(game, Options::default());
            assert_eq!(options.screen_size, Some((132, 176)));
            assert_eq!(options.j2me_keypad, Some(J2meKeypad::Siemens));
        }
        for other in [
            suite("StackAttackAdvanced", "Other", "1.0", ""),
            suite("StackAttackAdvanced", vendor, "2.0", ""),
            suite("SuperStackAttack", vendor, "2.4", "LG91"),
            suite("Super Stack Attack", vendor, "2.5", "LG91"),
        ] {
            let options = j2me_options(&other, Options::default());
            assert_eq!(options.screen_size, None);
            assert_eq!(options.j2me_keypad, None);
        }

        let explicit = Options {
            screen_size: Some((240, 320)),
            j2me_keypad: Some(J2meKeypad::Standard),
            ..Options::default()
        };
        let options = j2me_options(&lg3, explicit);
        assert_eq!(options.screen_size, Some((240, 320)));
        assert_eq!(options.j2me_keypad, Some(J2meKeypad::Standard));
    }

    #[test]
    fn screen_size_matches_app_identity() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default()).unwrap();
        writer
            .write_all(b"MIDlet-Name: Original name\nMIDlet-Vendor: www.elkware.com\nMIDlet-1: Game, , example.Main\n")
            .unwrap();
        let jar = writer.finish().unwrap().into_inner();
        let jad = b"MIDlet-Name: SpeedChaser\n".to_vec();
        let suite = J2MESuite::from_archive(BTreeMap::from([("game.jad".into(), jad), ("game.jar".into(), jar)])).unwrap();

        assert_eq!(j2me_options(&suite, Options::default()).screen_size, Some((101, 80)));

        let msd = b"MIDlet-1: Game, , example.Main\nDD-ProgName: 0050608483\n".to_vec();
        let files = BTreeMap::from([("0000000082.msd".into(), msd)]);
        let pid = SktEmulator::archive_id(&files).unwrap();
        let options = app_options(&pid, Options::default());
        assert_eq!(options.screen_size, Some((176, 220)));
        assert_eq!(options.phone_number, None);
        let explicit = Options {
            screen_size: Some((240, 320)),
            ..Options::default()
        };
        assert_eq!(app_options(&pid, explicit).screen_size, Some((240, 320)));
    }
}
