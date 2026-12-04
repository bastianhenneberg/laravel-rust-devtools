//! When the service provider turns the developer tools on, and when it refuses to start.
//!
//! The provider's collector joins the subscriber `init_logging` installs, once a process, so each
//! test that serves a request runs again in a process of its own. Each runs a request and then a
//! job: a job waits until everything before it is written, so whether the history holds both, or
//! wasn't made at all, is known without waiting.

use std::path::{Path, PathBuf};

use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;

use super::alone;
use crate::DevtoolsServiceProvider;
#[cfg(debug_assertions)]
use crate::file_store::FileStore;
#[cfg(debug_assertions)]
use crate::store::Store;
#[cfg(debug_assertions)]
use crate::trace::TraceKind;

#[derive(Debug, Queueable)]
struct SendInvoice {
    order: u32,
}

#[job]
impl SendInvoice {
    async fn handle(self) -> laravel::Result<()> {
        laravel::db::query!("SELECT 1").statement().await?;
        Ok(())
    }
}

/// A file of a crate Cargo downloaded, as its `log` line names it.
const DOWNLOADED_FILE: &str =
    "/home/dev/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-permissions-0.1.0/src/lib.rs";

/// An application with the developer tools, its root in a directory of its own.
fn create(root: &Path, envs: &[(&str, &str)]) -> Application {
    create_with(root, envs, DevtoolsServiceProvider::new())
}

/// An application with the developer tools as `provider` sets them up.
fn create_with(root: &Path, envs: &[(&str, &str)], provider: DevtoolsServiceProvider) -> Application {
    let _ = std::fs::remove_dir_all(root);
    super::configure()
        .with_envs([("APP_BASE_PATH", root.to_string_lossy().as_ref())])
        .with_envs(envs.iter().copied())
        .with_providers(move |providers| {
            providers.add(provider);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/orders", async || {
                    tracing::warn!(error = "card of top-secret@example.com declined", "payment failed");
                    log::logger().log(
                        &log::Record::builder()
                            .level(log::Level::Warn)
                            .target("laravel_rust_permissions")
                            .file(Some(DOWNLOADED_FILE))
                            .line(Some(1))
                            .args(format_args!("permission checked"))
                            .build(),
                    );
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
    Root(super::scratch().join(format!("provider-{test}-{}", std::process::id())))
}

/// Serve `GET /orders` and run a job, as the application's process.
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

/// Whether the developer tools never made a history under `root`.
fn no_history(root: &Path) -> bool {
    !root.join("storage/devtools").exists()
}

/// The history the developer tools keep under `root`; `None` when they never made one.
#[cfg(debug_assertions)]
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

/// The lines of the request in the history under `root`.
#[cfg(debug_assertions)]
fn request_lines(root: &Path) -> Vec<crate::trace::LogRecord> {
    let store = FileStore::new(root.join("storage/devtools"));
    let request = store
        .list()
        .unwrap()
        .into_iter()
        .find(|summary| summary.kind == TraceKind::Request)
        .unwrap();
    store.get(request.id).unwrap().unwrap().logs
}

/// The payment line of the request in the history under `root`.
#[cfg(debug_assertions)]
fn payment_line(root: &Path) -> crate::trace::LogRecord {
    request_lines(root)
        .into_iter()
        .find(|line| line.message == "payment failed")
        .unwrap()
}

#[cfg(debug_assertions)]
#[test]
fn a_local_application_records_into_its_storage() {
    if !alone!(a_local_application_records_into_its_storage) {
        return;
    }
    let root = root("local");
    serve(&create(&root, &[("APP_ENV", "local")]));

    assert_eq!(
        history(&root),
        Some(vec![
            (TraceKind::Job, format!("{}::SendInvoice", module_path!())),
            (TraceKind::Request, "GET /orders".to_owned()),
        ])
    );
    // What an error says stays masked until the application asks for it.
    assert_eq!(payment_line(&root).fields["error"], "[masked]");
}

#[cfg(debug_assertions)]
#[test]
fn an_application_may_ask_for_what_errors_say() {
    if !alone!(an_application_may_ask_for_what_errors_say) {
        return;
    }
    let root = root("error-text");
    serve(&create(&root, &[("APP_ENV", "local"), ("DEVTOOLS_ERROR_TEXT", "true")]));

    assert_eq!(
        payment_line(&root).fields["error"],
        "card of top-secret@example.com declined"
    );
}

#[cfg(debug_assertions)]
#[test]
fn an_application_may_name_downloaded_crates_to_record() {
    if !alone!(an_application_may_name_downloaded_crates_to_record) {
        return;
    }
    let root = root("crates");
    serve(&create_with(
        &root,
        &[("APP_ENV", "local")],
        DevtoolsServiceProvider::new().with_crates(["laravel-rust-permissions"]),
    ));

    let messages: Vec<String> = request_lines(&root).into_iter().map(|line| line.message).collect();
    assert!(messages.contains(&"permission checked".to_owned()), "{messages:?}");
}

#[test]
fn a_local_application_may_turn_them_off() {
    if !alone!(a_local_application_may_turn_them_off) {
        return;
    }
    let root = root("off");
    serve(&create(&root, &[("APP_ENV", "local"), ("DEVTOOLS_ENABLED", "false")]));

    assert!(no_history(&root));
    assert!(!root.exists(), "nothing of the application was written");
}

#[test]
fn an_application_s_tests_run_without_them_even_when_asked() {
    if !alone!(an_application_s_tests_run_without_them_even_when_asked) {
        return;
    }
    let root = root("testing");
    serve(&create(&root, &[("APP_ENV", "testing"), ("DEVTOOLS_ENABLED", "true")]));

    assert!(no_history(&root));
    assert!(!root.exists(), "nothing of the application was written");
}

#[test]
fn a_production_application_runs_without_them() {
    if !alone!(a_production_application_runs_without_them) {
        return;
    }
    let root = root("production");
    serve(&create(&root, &[("APP_ENV", "production")]));

    assert!(no_history(&root));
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

/// An application asks whether the developer tools run before it offers anything about them: where
/// they run, and in its tests when they ask for them, which don't run them. A release build has
/// none.
#[test]
fn an_application_may_ask_whether_they_run() {
    for (envs, expected) in [
        (&[("APP_ENV", "local")][..], true),
        (&[("APP_ENV", "local"), ("DEVTOOLS_ENABLED", "false")], false),
        (&[("APP_ENV", "local"), ("DEVTOOLS_ENABLED", "true")], true),
        (&[("APP_ENV", "staging")], false),
        (&[("APP_ENV", "production")], false),
        (&[("APP_ENV", "testing")], false),
        (&[("APP_ENV", "testing"), ("DEVTOOLS_ENABLED", "true")], true),
        (&[("APP_ENV", "testing"), ("DEVTOOLS_ENABLED", "false")], false),
    ] {
        let root = root("active");
        let app = create(&root, envs);

        assert_eq!(
            DevtoolsServiceProvider::is_active(app.config()),
            expected && cfg!(debug_assertions),
            "{envs:?}"
        );
    }
}

/// An application without the provider, as one that adds it only in some builds, may ask too:
/// the developer tools don't run there.
#[test]
fn an_application_without_them_may_ask_whether_they_run() {
    for env in ["local", "testing", "production"] {
        let app = super::configure()
            .with_envs([("APP_ENV", env), ("DEVTOOLS_ENABLED", "true")])
            .create();

        assert!(!DevtoolsServiceProvider::is_active(app.config()), "{env}");
    }
}

/// The launcher, the panel's script and its styles are compiled into a debug build, and a release
/// build has none of them: the test's own executable, built either way, holds their bytes or doesn't.
#[test]
fn only_a_debug_build_holds_the_built_files() {
    let executable = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    for file in ["launcher.js", "panel.js", "panel.css"] {
        let built = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("dist").join(file)).unwrap();
        let probe = &built[..256];

        assert_eq!(
            executable.windows(probe.len()).any(|window| window == probe),
            cfg!(debug_assertions),
            "{file}"
        );
    }
}

/// Lets everyone in, wherever they are.
#[cfg(not(debug_assertions))]
struct Everyone;

#[cfg(not(debug_assertions))]
impl crate::DevtoolsGate for Everyone {
    fn allows(&self, _request: &laravel::http::Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(true))
    }
}

/// A release build has nothing of the developer tools: not with `APP_ENV=local`, not for whom an
/// admitting gate lets in, and nothing to refuse when asked for them elsewhere. `cargo test
/// --release` runs it.
#[cfg(not(debug_assertions))]
#[test]
fn a_release_build_has_none_of_them() {
    if !alone!(a_release_build_has_none_of_them) {
        return;
    }
    let root = root("release");
    serve(&create(&root, &[("APP_ENV", "local")]));
    assert!(no_history(&root));
    assert!(!root.exists(), "nothing of the application was written");

    let app = create(&root, &[("APP_ENV", "production"), ("DEVTOOLS_ENABLED", "true")]);
    let local = create(&root, &[("APP_ENV", "local"), ("DEVTOOLS_KEY", "k")]);
    let admitted = create_with(
        &root,
        &[("APP_ENV", "local"), ("DEVTOOLS_LOCAL", "false")],
        DevtoolsServiceProvider::new().with_admitting_gate(Everyone),
    );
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
            local.get("/_devtools").await.assert_not_found();
            local.get("/_devtools/panel.js").await.assert_not_found();
            local.get("/orders").await.assert_header_missing("x-devtools-trace");
            admitted.boot().await.unwrap();
            admitted.get("/_devtools/api/traces").await.assert_not_found();
            admitted.get("/_devtools").await.assert_not_found();
            admitted.get("/orders").await.assert_header_missing("x-devtools-trace");
        });
}
