use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
    path::Path,
};

use serde::Deserialize;
use zip::{ZipWriter, write::SimpleFileOptions};

use wie_backend::{Emulator, Options, Platform, extract_zip};
use wie_gnex::{GnexEmulator, sgs_title};
use wie_j2me::{J2MEEmulator, J2MESuite};
use wie_ktf::KtfEmulator;
use wie_lgt::LgtEmulator;
use wie_skt::SktEmulator;

pub struct AppMetadata {
    pub id: String,
    pub title: String,
    pub icon: Option<Vec<u8>>,
}

pub enum FileType {
    Gnex,
    Ktf,
    Lgt,
    Skt,
    J2me,
}

impl FileType {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Gnex => "gnex",
            Self::Ktf => "ktf",
            Self::Lgt => "lgt",
            Self::Skt => "skt",
            Self::J2me => "j2me",
        }
    }
}

fn sgs_member(files: &BTreeMap<String, Vec<u8>>) -> anyhow::Result<&str> {
    let mut members = files.keys().filter(|name| name.to_ascii_lowercase().ends_with(".sgs"));
    let name = members
        .next()
        .ok_or_else(|| anyhow::anyhow!("Archive does not contain a JAR or SGS file"))?;
    anyhow::ensure!(members.next().is_none(), "Archive contains multiple SGS programs");
    Ok(name)
}

fn sgs_stem(filename: &str) -> anyhow::Result<&str> {
    Path::new(filename)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| anyhow::anyhow!("Missing SGS filename"))
}

pub fn determine_file_type(filename: &str, bytes: &[u8]) -> anyhow::Result<FileType> {
    let filename = filename.to_ascii_lowercase();
    if filename.ends_with(".zip") {
        let files = extract_zip(bytes)?;
        if !files.keys().any(|name| name.to_ascii_lowercase().ends_with(".jar")) {
            let member = sgs_member(&files)?;
            sgs_title(&files[member])?;
            return Ok(FileType::Gnex);
        }
        if KtfEmulator::loadable_archive(&files) {
            KtfEmulator::validate_archive(&files)?;
            Ok(FileType::Ktf)
        } else if LgtEmulator::loadable_archive(&files) {
            Ok(FileType::Lgt)
        } else if SktEmulator::loadable_archive(&files) {
            Ok(FileType::Skt)
        } else if J2MESuite::loadable_archive(&files) {
            Ok(FileType::J2me)
        } else {
            anyhow::bail!("Unknown archive format");
        }
    } else if filename.ends_with(".sgs") {
        sgs_title(bytes)?;
        Ok(FileType::Gnex)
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
    } else {
        anyhow::bail!("Unknown file format");
    }
}

pub fn extract_app_metadata(filename: &str, bytes: &[u8], file_type: FileType) -> anyhow::Result<AppMetadata> {
    let filename = filename.rsplit(['/', '\\']).next().unwrap();
    let lowercase_filename = filename.to_ascii_lowercase();
    let metadata = match file_type {
        FileType::Gnex => {
            let files;
            let (name, bytes) = if lowercase_filename.ends_with(".zip") {
                files = extract_zip(bytes)?;
                let member = sgs_member(&files)?;
                (member, files[member].as_slice())
            } else {
                (filename, bytes)
            };
            let id = sgs_stem(name)?.to_owned();
            let title = sgs_title(bytes)?;
            Some((id.clone(), if title.is_empty() { id } else { title }, None))
        }
        FileType::Ktf if lowercase_filename.ends_with(".zip") => {
            let files = extract_zip(bytes)?;
            KtfEmulator::archive_id(&files)
                .zip(KtfEmulator::archive_title(&files))
                .map(|(id, title)| (id, title, KtfEmulator::archive_icon(&files)))
        }
        FileType::Lgt if lowercase_filename.ends_with(".zip") => {
            let files = extract_zip(bytes)?;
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
        FileType::J2me if lowercase_filename.ends_with(".zip") => {
            let files = extract_zip(bytes)?;
            J2MESuite::archive_title(&files).map(|title| (title.clone(), title, J2MESuite::archive_icon(&files)))
        }
        FileType::J2me => J2MESuite::jar_metadata(bytes)?.map(|(title, icon)| (title.clone(), title, icon)),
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
    j2me: Vec<J2meApp>,
}

#[derive(Deserialize)]
struct App {
    pid: String,
    phone_number: Option<String>,
    screen_size: Option<(u32, u32)>,
}

#[derive(Deserialize)]
struct J2meApp {
    name: String,
    vendor: String,
    screen_size: (u32, u32),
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
    if options.screen_size.is_none()
        && let Some((name, vendor)) = suite.identity()
    {
        let apps: Apps = toml::from_str(APPS_TOML).expect("parse data/apps.toml");
        options.screen_size = apps
            .j2me
            .into_iter()
            .find(|app| app.name == name && app.vendor == vendor)
            .map(|app| app.screen_size);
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
    let files = lowercase_filename.ends_with(".zip").then(|| extract_zip(&bytes)).transpose()?;
    let additional_archives = additional_archives
        .iter()
        .map(|archive| extract_zip(archive))
        .collect::<Result<Vec<_>, _>>()?;
    let pid = files.as_ref().and_then(|files| match file_type {
        FileType::Ktf => KtfEmulator::archive_id(files),
        FileType::Lgt => LgtEmulator::archive_id(files),
        FileType::Skt => SktEmulator::archive_id(files),
        FileType::Gnex | FileType::J2me => None,
    });
    if let Some(pid) = pid {
        options = app_options(&pid, options);
    }
    Ok(match (file_type, files) {
        (FileType::Gnex, files) => {
            let (name, bytes, companions) = if let Some(mut files) = files {
                let name = sgs_member(&files)?.to_owned();
                let bytes = files.remove(&name).unwrap();
                let directory = name.rsplit_once('/').map_or("", |(parent, _)| &name[..parent.len() + 1]);
                let companions = files
                    .into_iter()
                    .filter_map(|(name, bytes)| Some((name.strip_prefix(directory)?.to_owned(), bytes)))
                    .collect();
                (name, bytes, companions)
            } else {
                (filename.to_owned(), bytes, BTreeMap::new())
            };
            let files = companions.into_iter().chain(additional_archives.into_iter().flatten());
            Box::new(GnexEmulator::new(platform, sgs_stem(&name)?, &bytes, files, options)?)
        }
        (FileType::Ktf, Some(files)) => Box::new(KtfEmulator::from_archive(platform, files, additional_archives, options)?),
        (FileType::Lgt, Some(files)) => Box::new(LgtEmulator::from_archive(platform, files, additional_archives, options)?),
        (FileType::Skt, Some(files)) => Box::new(SktEmulator::from_archive(platform, files, additional_archives, options)?),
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
    })
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        io::{Cursor, Write},
    };

    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::{FileType, J2MESuite, Options, SktEmulator, app_options, determine_file_type, extract_app_metadata, j2me_options, pack_j2me_suite};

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
