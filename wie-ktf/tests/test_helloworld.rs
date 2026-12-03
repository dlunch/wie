use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
    mem::{offset_of, size_of},
    sync::Arc,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use bytemuck::{bytes_of, cast_slice};
use futures::FutureExt;
use wipi_types::ktf::mn::{MN_IMAGE_MARKER, MnImageDescriptor, MnImageHeader};
use zip::{ZipWriter, write::SimpleFileOptions};

use test_utils::{TestNativeExecutor, TestPlatform, TestPlatformEvent};
use wie_backend::{Emulator, Options, extract_zip};
use wie_ktf::{KtfEmulator, dump_image};
use wie_util::{Result, WieError};

fn zip_files(files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
pub fn test_helloworld() -> Result<()> {
    let executor = TestNativeExecutor::new();
    let executed = executor.executed.clone();

    for (aot, prefix) in [
        (None, Some("")),
        (Some(Box::new(executor) as _), Some("P/")),
        (None, Some("p/")),
        (None, None),
    ] {
        let stdout = Arc::new(Mutex::new(Vec::new()));
        let exited = Arc::new(AtomicBool::new(false));

        let stdout_clone = stdout.clone();
        let exited_clone = exited.clone();
        let event_handler = move |event| match event {
            TestPlatformEvent::Stdout(buf) => {
                stdout_clone.lock().unwrap().extend(buf);
            }
            TestPlatformEvent::Exit => {
                exited_clone.store(true, Ordering::SeqCst);
            }
        };

        let platform = Box::new(TestPlatform::with_event_handler(event_handler));

        let mut archive = extract_zip(include_bytes!("data/helloworld_ktf.zip"))?;
        assert_eq!(KtfEmulator::archive_id(&archive).as_deref(), Some("PD000000"));
        let options = Options { aot, ..Default::default() };
        let mut emulator = if let Some(prefix) = prefix {
            let jar = archive.remove("00000000.jar").unwrap();
            archive.insert(format!("{prefix}00000000.jar"), jar);
            KtfEmulator::validate_archive(&archive)?;
            KtfEmulator::from_archive(platform, archive, Vec::new(), options)?
        } else {
            let mut jar = extract_zip(&archive["00000000.jar"])?;
            jar.insert("META-INF/MANIFEST.MF".into(), b"MIDlet-1: Hello, /icon.png,\r\n Clet\r\n".to_vec());
            KtfEmulator::from_jar(platform, "00000000.jar", zip_files(&jar), "", "", options)?
        };

        while !exited.load(Ordering::SeqCst) {
            emulator.tick()?;
        }

        let stdout_str = String::from_utf8(stdout.lock().unwrap().clone()).unwrap();
        assert_eq!(stdout_str, "Hello, world! 2024\n");
    }

    assert!(executed.load(Ordering::Relaxed), "hello-world must execute native instructions");

    Ok(())
}

#[test]
fn test_unsupported_client_header() -> Result<()> {
    let header = *b"not a binary";
    let mut archive = extract_zip(include_bytes!("data/helloworld_ktf.zip"))?;
    let mut jar = extract_zip(&archive["00000000.jar"])?;
    *jar.get_mut("client.bin36").unwrap() = header.to_vec();
    let jar = zip_files(&jar);
    assert!(KtfEmulator::loadable_jar(&jar));
    archive.insert("00000000.jar".into(), jar.clone());

    let result = KtfEmulator::from_jar(Box::new(TestPlatform::new()), "00000000.jar", jar, "", "", Options::default());
    assert!(matches!(result, Err(WieError::FatalError(message)) if message == "Unsupported KTF client.bin format"));

    let zip = zip_files(&archive);
    let result = KtfEmulator::from_archive(Box::new(TestPlatform::new()), archive, Vec::new(), Options::default());
    assert!(matches!(result, Err(WieError::FatalError(message)) if message == "Unsupported KTF client.bin format"));

    let result = dump_image(&zip)
        .now_or_never()
        .expect("unsupported images must fail before native execution");
    assert!(matches!(result, Err(WieError::FatalError(message)) if message == "Unsupported KTF client.bin format"));

    Ok(())
}

#[test]
fn test_dump_mn_client_image() -> Result<()> {
    const DUMP_BASE: u32 = 0x100000;

    let code_start = size_of::<MnImageDescriptor>() as u32;
    let data_start = code_start + size_of::<u32>() as u32;
    let relocations = [
        data_start + size_of::<u32>() as u32,
        offset_of!(MnImageDescriptor, ptr_bss_data) as u32,
        offset_of!(MnImageDescriptor, ptr_class_table) as u32,
        offset_of!(MnImageDescriptor, ptr_runtime_strings) as u32,
        offset_of!(MnImageDescriptor, ptr_symbols) as u32,
        offset_of!(MnImageDescriptor, ptr_dispatch) as u32,
        offset_of!(MnImageDescriptor, ptr_got_start) as u32,
        offset_of!(MnImageDescriptor, ptr_got_end) as u32,
        offset_of!(MnImageDescriptor, fn_entry) as u32,
        data_start,
    ];
    let header = MnImageHeader {
        bss_size: size_of::<u32>() as u32,
        relocation_count: relocations.len() as u32,
    };
    let code = [0x4770_2000u32, code_start, code_start + 1];
    let got_start = code_start + size_of_val(&code) as u32;
    let got = [0, 0, 0, code_start + 1];
    let got_end = got_start + size_of_val(&got) as u32;
    let descriptor = MnImageDescriptor {
        ptr_class_table: code_start,
        unk1: 0,
        ptr_bss_data: got_end,
        ptr_runtime_strings: code_start,
        ptr_symbols: code_start,
        ptr_dispatch: code_start,
        ptr_got_start: got_start,
        ptr_got_end: got_end,
        marker1: MN_IMAGE_MARKER,
        fn_entry: code_start + 1,
        marker2: MN_IMAGE_MARKER,
    };
    let mut binary = [
        bytes_of(&header),
        cast_slice(&relocations),
        bytes_of(&descriptor),
        cast_slice(&code),
        cast_slice(&got),
    ]
    .concat();
    let jar = zip_files(&BTreeMap::from([("client.bin4".into(), binary.clone())]));
    KtfEmulator::validate_jar(&jar)?;
    let archive = zip_files(&BTreeMap::from([("__adf__".into(), b"AID:test\n".to_vec()), ("test.jar".into(), jar)]));
    let image = dump_image(&archive)
        .now_or_never()
        .expect("MN relocation runs without executing guest code")?;
    let descriptor: MnImageDescriptor = bytemuck::pod_read_unaligned(&image[..size_of::<MnImageDescriptor>()]);
    assert_eq!(descriptor.fn_entry, DUMP_BASE + code_start + 1);
    assert_eq!(descriptor.ptr_bss_data, DUMP_BASE + got_end);
    assert_eq!(descriptor.ptr_got_start, DUMP_BASE + got_start);
    assert_eq!(
        &image[data_start as usize..got_start as usize],
        cast_slice::<_, u8>(&[DUMP_BASE + code_start, DUMP_BASE + code_start + 1]),
    );
    assert_eq!(
        &image[got_start as usize..got_end as usize],
        cast_slice::<_, u8>(&[0u32, 0, 0, DUMP_BASE + code_start + 1]),
    );
    assert_eq!(&image[got_end as usize..], &[0; 4]);

    binary[size_of::<MnImageHeader>()..size_of::<MnImageHeader>() + size_of::<u32>()].copy_from_slice(&got_start.to_le_bytes());
    let jar = zip_files(&BTreeMap::from([("client.bin4".into(), binary)]));
    KtfEmulator::validate_jar(&jar)?;
    let archive = zip_files(&BTreeMap::from([("__adf__".into(), b"AID:test\n".to_vec()), ("test.jar".into(), jar)]));
    let result = dump_image(&archive).now_or_never().unwrap();
    assert!(matches!(result, Err(WieError::FatalError(message)) if message.contains("relocation location")));

    Ok(())
}
