//! Two processes of one application, a server and a queue worker, writing to one history.
//!
//! The test starts its own binary a second time as the worker: with `WORKER` set, the test runs a
//! job and ends, as a worker process would.
//!
//! The second process runs a real job with `dispatch_sync`, which opens the same framework span as
//! `queue:work` does (`Payload::run_once`). What the store sees is a job's trace from another
//! process, so polling a database queue would add nothing to the test but a jobs table. A real
//! worker's path is checked when connect-manager-rust installs the toolbar.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;
use laravel_rust_devtools::{Collector, FileStore, Store, TraceKind};
use tracing::subscriber::DefaultGuard;
use tracing_subscriber::layer::SubscriberExt;

/// Where the worker writes, in the worker's environment.
const WORKER: &str = "LARAVEL_RUST_DEVTOOLS_TEST_WORKER";

#[derive(Debug, Queueable)]
pub struct SendInvoice {
    pub order: u32,
}

#[job]
impl SendInvoice {
    async fn handle(self) -> laravel::Result<()> {
        laravel::db::query!("SELECT 1").statement().await?;
        tracing::info!(order = self.order, "invoice sent");
        Ok(())
    }
}

fn create() -> Application {
    common::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/orders", async || "orders");
            });
        })
        .create()
}

/// Record into a file store in `directory` on this test's thread. The guard goes before the store
/// is dropped, which writes what is still waiting.
fn recording(directory: &Path) -> DefaultGuard {
    let collector = Collector::new(FileStore::new(directory));
    tracing::subscriber::set_default(tracing_subscriber::registry().with(collector))
}

fn directory() -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    directory
}

#[laravel::test(app = create)]
async fn a_worker_s_jobs_and_the_server_s_requests_share_one_history(app: Application) -> laravel::Result<()> {
    if let Some(directory) = std::env::var_os(WORKER) {
        // The worker: its job's trace is written before the process ends, though nothing drops
        // the store and the process ends at once.
        let recording = recording(Path::new(&directory));
        SendInvoice { order: 7 }.dispatch_sync().await?;
        std::mem::forget(recording);
        std::process::exit(0);
    }

    let directory = directory();
    let recording = recording(&directory);
    app.get("/orders").await.assert_ok();
    drop(recording);

    let worker = Command::new(std::env::current_exe()?)
        .args([
            "a_worker_s_jobs_and_the_server_s_requests_share_one_history",
            "--exact",
            "--quiet",
        ])
        .env(WORKER, &directory)
        .output()?;
    assert!(worker.status.success(), "{worker:?}");

    // As the server sees the history after a restart.
    let store = FileStore::new(&directory);
    let traces: Vec<(TraceKind, String)> = store
        .list()
        .unwrap()
        .into_iter()
        .map(|summary| (summary.kind, summary.name))
        .collect();
    assert_eq!(
        traces,
        [
            (TraceKind::Job, "file_store::SendInvoice".to_owned()),
            (TraceKind::Request, "GET /orders".to_owned()),
        ]
    );
    let job = store.get(store.list().unwrap()[0].id).unwrap().unwrap();
    assert_eq!(job.logs[0].message, "invoice sent");

    std::fs::remove_dir_all(directory)?;
    Ok(())
}
