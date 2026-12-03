//! The file store's warnings name their cause. The writer warns on a thread of its own, so the test
//! needs the process's subscriber, in a binary of its own that no other test shares.

use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use laravel_rust_devtools::{FileStore, Store, Trace};

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl io::Write for Captured {
    #[expect(
        clippy::unwrap_used,
        reason = "a test helper: a writer poisoned by a failed test fails the test"
    )]
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The ID of a trace that started `ago`, the `n`th of its millisecond.
#[expect(clippy::unwrap_used, reason = "a test helper: a clock before 1970 fails the test")]
fn id(ago: Duration, n: u32) -> String {
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .checked_sub(ago)
        .unwrap();
    format!("{:012x}{n:020x}", started.as_millis())
}

#[test]
fn a_warning_says_why() {
    let captured = Captured::default();
    let writer = captured.clone();
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .init();
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("warnings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    // A directory under the name of an older trace, which removing files doesn't take away.
    std::fs::create_dir_all(directory.join(format!("{}.json", id(Duration::from_secs(60), 1)))).unwrap();

    let store = FileStore::new(&directory).with_capacity(1);
    let job: Trace = serde_json::from_value(serde_json::json!({
        "id": id(Duration::ZERO, 2),
        "kind": "job",
        "name": "job",
        "started_at_ms": 0,
        "duration_us": 0,
        "status": null,
        "failed": false,
        "fields": {},
        "spans": [],
        "logs": [],
        "dropped": { "spans": 0, "logs": 0 },
    }))
    .unwrap();
    store.put(job);
    drop(store);
    std::fs::remove_dir_all(&directory).unwrap();

    let output = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert!(output.contains("old traces couldn't be removed"), "{output}");
    // The cause, as the operating system words it.
    assert!(
        output.to_lowercase().contains("error.sources=[is a directory"),
        "{output}"
    );
}
