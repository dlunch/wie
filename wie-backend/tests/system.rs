use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use test_utils::{TestClock, TestPlatform};
use wie_backend::{DefaultTaskRunner, System};
use wie_util::Result;

#[test]
fn sleep_waits_from_the_call_time_after_task_work() -> Result<()> {
    let clock = TestClock::new();
    clock.set(1000);
    let system = System::new(Box::new(TestPlatform::with_clock(clock.clone())), "test", "test", DefaultTaskRunner);
    let completed = Arc::new(AtomicBool::new(false));
    let task_system = system.clone();
    let task_clock = clock.clone();
    let task_completed = completed.clone();
    system.spawn(async move || {
        // Simulate work between the executor's poll and the sleep request.
        task_clock.advance(35);
        task_system.sleep(115).await;
        task_completed.store(true, Ordering::SeqCst);
        Ok(())
    });

    system.tick()?;
    for now in [1115, 1149] {
        clock.set(now);
        system.tick()?;
        assert!(!completed.load(Ordering::SeqCst), "sleep resumed early at {now}");
    }
    clock.set(1150);
    system.tick()?;
    assert!(completed.load(Ordering::SeqCst));
    Ok(())
}

#[futures_test::test]
async fn first_persistent_truncate_materializes_virtual_data() -> Result<()> {
    let system = System::new(Box::new(TestPlatform::new()), "test", "test", DefaultTaskRunner);
    let fs = system.filesystem();
    fs.add_virtual("truncate.dat", vec![1, 2, 3, 4]);

    assert!(fs.truncate("truncate.dat", 2).await?);

    let mut buf = [0u8; 2];
    assert_eq!(fs.read("truncate.dat", 0, 2, &mut buf).await?, Some(2));
    assert_eq!(buf, [1, 2]);
    Ok(())
}

#[futures_test::test]
async fn removed_packaged_file_is_gone_with_and_without_a_persistent_override() -> Result<()> {
    let system = System::new(Box::new(TestPlatform::new()), "test", "test", DefaultTaskRunner);
    let fs = system.filesystem();
    fs.add_virtual("packaged.dat", vec![1, 2]);
    fs.add_virtual("overridden.dat", vec![1, 2]);
    fs.write("overridden.dat", 0, &[3]).await?;

    for path in ["packaged.dat", "overridden.dat"] {
        assert!(fs.remove(path).await?);
        assert_eq!(fs.size(path).await?, None);
        assert!(!fs.remove(path).await?);
    }
    Ok(())
}
