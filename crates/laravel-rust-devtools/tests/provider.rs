//! When the service provider turns the developer tools on, and when it refuses to start.
//!
//! The provider's collector joins the subscriber `init_logging` installs, once a process, so each
//! test that serves a request runs again in a process of its own. Each runs a request and then a
//! job: a job waits until everything before it is written, so whether the history holds both, or
//! wasn't made at all, is known without waiting.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;
use laravel_rust_devtools::{DevtoolsServiceProvider, FileStore, Store, TraceKind};

/// The test a process runs on its own, in that process's environment.
const ALONE: &str = "LARAVEL_RUST_DEVTOOLS_TEST_ALONE";

#[derive(Debug, Queueable)]
pub struct SendInvoice {
    pub order: u32,
}

#[job]
impl SendInvoice {
    async fn handle(self) -> laravel::Result<()> {
        laravel::db::query!("SELECT 1").statement().await?;
        Ok(())
    }
}

/// Whether this process is the one to run `test`. Otherwise it runs `test` in a new process and
/// fails when that does.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a process that can't start fails the test"
)]
fn alone(test: &str) -> bool {
    if std::env::var(ALONE).is_ok_and(|alone| alone == test) {
        return true;
    }
    let run = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env(ALONE, test)
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    false
}

/// An application with the developer tools, its root in a directory of its own.
fn create(root: &Path, envs: &[(&str, &str)]) -> Application {
    let _ = std::fs::remove_dir_all(root);
    common::configure()
        .with_envs([("APP_BASE_PATH", root.to_string_lossy().as_ref())])
        .with_envs(envs.iter().copied())
        .with_providers(|providers| {
            providers.add(DevtoolsServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/orders", async || {
                    tracing::warn!(error = "card of top-secret@example.com declined", "payment failed");
                    "orders"
                });
            });
        })
        .create()
}

/// The root of a test's application, removed when the test ends, also when it fails.
struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Root {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

fn root(test: &str) -> Root {
    Root(Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("provider-{test}-{}", std::process::id())))
}

/// Serve `GET /orders` and run a job, as the application's process.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a logger or runtime that fails fails the test"
)]
fn serve(app: &Application) {
    let _logger = app.init_logging().unwrap();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            app.boot().await.unwrap();
            app.get("/orders").await.assert_ok();
            app.scope(async || SendInvoice { order: 7 }.dispatch_sync().await)
                .await
                .unwrap();
        });
}

/// The history the developer tools keep under `root`; `None` when they never made one.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a history that can't be read fails the test"
)]
fn history(root: &Path) -> Option<Vec<(TraceKind, String)>> {
    let directory = root.join("storage/devtools");
    directory.exists().then(|| {
        FileStore::new(directory)
            .list()
            .unwrap()
            .into_iter()
            .map(|summary| (summary.kind, summary.name))
            .collect()
    })
}

/// The payment line of the request in the history under `root`.
#[cfg(debug_assertions)]
#[expect(clippy::unwrap_used, reason = "a test helper: a missing line fails the test")]
fn payment_line(root: &Path) -> laravel_rust_devtools::LogRecord {
    let store = FileStore::new(root.join("storage/devtools"));
    let request = store
        .list()
        .unwrap()
        .into_iter()
        .find(|summary| summary.kind == TraceKind::Request)
        .unwrap();
    let trace = store.get(request.id).unwrap().unwrap();
    trace
        .logs
        .into_iter()
        .find(|line| line.message == "payment failed")
        .unwrap()
}

#[cfg(debug_assertions)]
#[test]
fn a_local_application_records_into_its_storage() {
    if !alone("a_local_application_records_into_its_storage") {
        return;
    }
    let root = root("local");
    serve(&create(&root, &[("APP_ENV", "local")]));

    assert_eq!(
        history(&root),
        Some(vec![
            (TraceKind::Job, "provider::SendInvoice".to_owned()),
            (TraceKind::Request, "GET /orders".to_owned()),
        ])
    );
    // What an error says stays masked until the application asks for it.
    assert_eq!(payment_line(&root).fields["error"], "[masked]");
}

#[cfg(debug_assertions)]
#[test]
fn an_application_may_ask_for_what_errors_say() {
    if !alone("an_application_may_ask_for_what_errors_say") {
        return;
    }
    let root = root("error-text");
    serve(&create(&root, &[("APP_ENV", "local"), ("DEVTOOLS_ERROR_TEXT", "true")]));

    assert_eq!(
        payment_line(&root).fields["error"],
        "card of top-secret@example.com declined"
    );
}

#[test]
fn a_local_application_may_turn_them_off() {
    if !alone("a_local_application_may_turn_them_off") {
        return;
    }
    let root = root("off");
    serve(&create(&root, &[("APP_ENV", "local"), ("DEVTOOLS_ENABLED", "false")]));

    assert_eq!(history(&root), None);
    assert!(!root.exists(), "nothing of the application was written");
}

#[test]
fn an_application_s_tests_run_without_them_even_when_asked() {
    if !alone("an_application_s_tests_run_without_them_even_when_asked") {
        return;
    }
    let root = root("testing");
    serve(&create(&root, &[("APP_ENV", "testing"), ("DEVTOOLS_ENABLED", "true")]));

    assert_eq!(history(&root), None);
    assert!(!root.exists(), "nothing of the application was written");
}

#[test]
fn a_production_application_runs_without_them() {
    if !alone("a_production_application_runs_without_them") {
        return;
    }
    let root = root("production");
    serve(&create(&root, &[("APP_ENV", "production")]));

    assert_eq!(history(&root), None);
    assert!(!root.exists(), "nothing of the application was written");
}

#[tokio::test]
async fn a_staging_application_starts_without_them() {
    let root = root("staging");
    let app = create(&root, &[("APP_ENV", "staging")]);

    app.boot().await.unwrap();
}

#[cfg(debug_assertions)]
#[tokio::test]
async fn an_application_that_asks_for_them_outside_local_doesn_t_start() {
    for environment in ["production", "staging"] {
        let root = root(environment);
        let app = create(&root, &[("APP_ENV", environment), ("DEVTOOLS_ENABLED", "true")]);

        let error = app.boot().await.unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("DevtoolsServiceProvider"), "{message}");
        assert!(message.contains("DEVTOOLS_ENABLED=true"), "{message}");
        assert!(message.contains(&format!("APP_ENV={environment}")), "{message}");
        // Production is also what an unset `APP_ENV` means, which the message says.
        assert_eq!(
            message.contains("unset APP_ENV"),
            environment == "production",
            "{message}"
        );
    }
}

/// The launcher's script is compiled into a debug build, and a release build has none of it: the
/// test's own executable, built either way, holds its bytes or doesn't.
#[test]
fn only_a_debug_build_holds_the_launcher() {
    let executable = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    let script = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/dist/launcher.js")).unwrap();
    let probe = &script[..256];

    assert_eq!(
        executable.windows(probe.len()).any(|window| window == probe),
        cfg!(debug_assertions)
    );
}

/// A release build has nothing of the developer tools: not with `APP_ENV=local`, and nothing to
/// refuse when asked for them elsewhere. `cargo test --release` runs it.
#[cfg(not(debug_assertions))]
#[test]
fn a_release_build_has_none_of_them() {
    if !alone("a_release_build_has_none_of_them") {
        return;
    }
    let root = root("release");
    serve(&create(&root, &[("APP_ENV", "local")]));
    assert_eq!(history(&root), None);
    assert!(!root.exists(), "nothing of the application was written");

    let app = create(&root, &[("APP_ENV", "production"), ("DEVTOOLS_ENABLED", "true")]);
    let local = create(&root, &[("APP_ENV", "local"), ("DEVTOOLS_KEY", "k")]);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            app.boot().await.unwrap();
            // No routes, no headers, and a key too short to start a debug build is never looked at.
            local.boot().await.unwrap();
            local.get("/_devtools/api/traces").await.assert_not_found();
            local.get("/_devtools/login").await.assert_not_found();
            local.get("/orders").await.assert_header_missing("x-devtools-trace");
        });
}
