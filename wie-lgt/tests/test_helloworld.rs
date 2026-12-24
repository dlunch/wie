use std::{
    sync::Arc,
    sync::{Mutex, atomic::Ordering},
};

use test_utils::{TestNativeExecutor, TestPlatform};
use wie_backend::{Emulator, NextTick, Options, extract_zip};
use wie_lgt::LgtEmulator;
use wie_util::Result;

#[test]
pub fn test_helloworld() -> Result<()> {
    let executor = TestNativeExecutor::new();
    let executed = executor.executed.clone();

    // Archives can store the entrypoint jar under a `P/` directory. `load()` strips that prefix
    // from every filesystem key, so the classpath name must be stripped the same way, or the
    // entrypoint fails to load with "Missing binary.mod in P/...".
    for (aot, jar_name) in [
        (None, "application.jar"),
        (Some(Box::new(executor) as _), "application.jar"),
        (None, "P/00000000.jar"),
    ] {
        let stdout = Arc::new(Mutex::new(Vec::new()));
        let stdout_clone = stdout.clone();
        let platform = Box::new(TestPlatform::with_stdout_handler(move |buf| {
            stdout_clone.lock().unwrap().extend_from_slice(buf)
        }));

        let mut archive = extract_zip(include_bytes!("data/helloworld_lgt.zip"))?;
        assert_eq!(LgtEmulator::archive_id(&archive).as_deref(), Some("PD000000"));
        let jar = archive.remove("00000000.jar").unwrap();
        archive.insert(jar_name.into(), jar);
        let mut emulator = LgtEmulator::from_archive(platform, archive, Vec::new(), Options { aot, ..Default::default() })?;

        while !matches!(emulator.tick()?, NextTick::Exited) {}

        let stdout_str = String::from_utf8(stdout.lock().unwrap().clone()).unwrap();
        assert_eq!(stdout_str, "Hello, world!");
    }

    assert!(executed.load(Ordering::Relaxed), "hello-world must execute native instructions");

    Ok(())
}
