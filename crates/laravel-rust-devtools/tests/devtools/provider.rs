//! When the service provider turns the developer tools on, and when it refuses to start.
//!
//! The provider's collector joins the subscriber `init_logging` installs, once a process, so each
//! test that serves a request runs again in a process of its own. Each runs a request and then a
//! job, and reads the history back the way the panel reads it, from `/_devtools/api`, which waits
//! until everything before it is written: whether the history holds both, or wasn't made at all, is
//! known without waiting longer.
// Test code: `clippy.toml`'s `allow-expect-in-tests` reaches a helper only inside `cfg(test)`.
#![cfg(test)]

use std::path::Path;

use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;
use laravel_rust_devtools::{DevtoolsConfig, DevtoolsServiceProvider, Enabled};
use serde_json::Value;

use crate::harness::{Root, alone};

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
    crate::harness::configure()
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

fn root(test: &str) -> Root {
    Root::named(&format!("provider-{test}"))
}

/// Serve `GET /orders` and run a job, as the application's process, and the traces its history
/// then holds, the newest first, as `/_devtools/api` gives them; none where it has no developer
/// tools.
fn serve(app: &Application) -> Vec<Value> {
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
            let listed = app.get("/_devtools/api/traces").await;
            let mut traces = Vec::new();
            if listed.status().is_success() {
                for summary in listed.json().as_array().into_iter().flatten() {
                    let id = summary["id"].as_str().unwrap();
                    traces.push(app.get(format!("/_devtools/api/traces/{id}")).await.json());
                }
            }
            traces
        })
}

/// Whether the developer tools never made a history under `root`.
fn no_history(root: &Path) -> bool {
    !root.join("storage/devtools").exists()
}

/// The kind and name of each of `traces`.
#[cfg(debug_assertions)]
fn listed(traces: &[Value]) -> Vec<(&str, &str)> {
    traces
        .iter()
        .map(|trace| (trace["kind"].as_str().unwrap(), trace["name"].as_str().unwrap()))
        .collect()
}

/// The messages of the lines of the request among `traces`.
#[cfg(debug_assertions)]
fn request_lines(traces: &[Value]) -> Vec<&Value> {
    let request = traces.iter().find(|trace| trace["kind"] == "request").unwrap();
    request["logs"].as_array().unwrap().iter().collect()
}

/// What the request's payment line among `traces` recorded of its error.
#[cfg(debug_assertions)]
fn payment_error(traces: &[Value]) -> &str {
    let line = request_lines(traces)
        .into_iter()
        .find(|line| line["message"] == "payment failed")
        .unwrap();
    line["fields"]["error"].as_str().unwrap()
}

#[cfg(debug_assertions)]
#[test]
fn a_local_application_records_into_its_storage() {
    if !alone!(a_local_application_records_into_its_storage) {
        return;
    }
    let root = root("local");
    let traces = serve(&create(&root, &[("APP_ENV", "local")]));

    assert!(root.join("storage/devtools").is_dir());
    let job = format!("{}::SendInvoice", module_path!());
    assert_eq!(listed(&traces), [("job", job.as_str()), ("request", "GET /orders")]);
    // What an error says stays masked until the application asks for it.
    assert_eq!(payment_error(&traces), "[masked]");
}

#[cfg(debug_assertions)]
#[test]
fn an_application_may_ask_for_what_errors_say() {
    if !alone!(an_application_may_ask_for_what_errors_say) {
        return;
    }
    let root = root("error-text");
    let traces = serve(&create(&root, &[("APP_ENV", "local"), ("DEVTOOLS_ERROR_TEXT", "true")]));

    assert_eq!(payment_error(&traces), "card of top-secret@example.com declined");
}

#[cfg(debug_assertions)]
#[test]
fn an_application_may_name_downloaded_crates_to_record() {
    if !alone!(an_application_may_name_downloaded_crates_to_record) {
        return;
    }
    let root = root("crates");
    let traces = serve(&create_with(
        &root,
        &[("APP_ENV", "local")],
        DevtoolsServiceProvider::new().with_crates(["laravel-rust-permissions"]),
    ));

    let messages: Vec<&Value> = request_lines(&traces)
        .into_iter()
        .map(|line| &line["message"])
        .collect();
    assert!(messages.contains(&&Value::from("permission checked")), "{messages:?}");
}

#[test]
fn a_local_application_may_turn_them_off() {
    if !alone!(a_local_application_may_turn_them_off) {
        return;
    }
    let root = root("off");
    assert_eq!(
        serve(&create(&root, &[("APP_ENV", "local"), ("DEVTOOLS_ENABLED", "false")])),
        Vec::<Value>::new()
    );
    assert!(no_history(&root));
    assert!(!root.exists(), "nothing of the application was written");
}

#[test]
fn an_application_s_tests_run_without_them_even_when_asked() {
    if !alone!(an_application_s_tests_run_without_them_even_when_asked) {
        return;
    }
    let root = root("testing");
    assert_eq!(
        serve(&create(&root, &[("APP_ENV", "testing"), ("DEVTOOLS_ENABLED", "true")])),
        Vec::<Value>::new()
    );
    assert!(no_history(&root));
    assert!(!root.exists(), "nothing of the application was written");
}

#[test]
fn a_production_application_runs_without_them() {
    if !alone!(a_production_application_runs_without_them) {
        return;
    }
    let root = root("production");
    assert_eq!(serve(&create(&root, &[("APP_ENV", "production")])), Vec::<Value>::new());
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
            DevtoolsServiceProvider::runs_with(app.config()),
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
        let app = crate::harness::configure()
            .with_envs([("APP_ENV", env), ("DEVTOOLS_ENABLED", "true")])
            .create();

        assert!(!DevtoolsServiceProvider::runs_with(app.config()), "{env}");
    }
}

/// The name before 0.6.2 answers as the new one.
#[test]
#[expect(deprecated, reason = "the old name stays until the next breaking release")]
fn the_name_before_0_6_2_answers_as_the_new_one() {
    for env in ["local", "production"] {
        let root = root("old-name");
        let app = create(&root, &[("APP_ENV", env)]);

        assert_eq!(
            DevtoolsServiceProvider::is_active(app.config()),
            DevtoolsServiceProvider::runs_with(app.config()),
            "{env}"
        );
    }
}

/// `DEVTOOLS_ENABLED` is a yes or a no, written any way the framework reads one; unset, the rules
/// decide. Anything else stops the application, in a release build too: a typo would turn the
/// developer tools on or off unnoticed.
#[test]
fn devtools_enabled_is_a_yes_a_no_or_unset() {
    for (value, expected) in [
        (None, Some(Enabled::Auto)),
        (Some("true"), Some(Enabled::Required)),
        (Some("yes"), Some(Enabled::Required)),
        (Some("1"), Some(Enabled::Required)),
        (Some("false"), Some(Enabled::Off)),
        (Some("off"), Some(Enabled::Off)),
        (Some("maybe"), None),
    ] {
        let envs: &[(&str, &str)] = match value {
            Some(value) => &[("DEVTOOLS_ENABLED", value)],
            None => &[],
        };
        let created = crate::harness::configure()
            .with_envs(envs.iter().copied())
            .with_providers(|providers| {
                providers.add(DevtoolsServiceProvider::new());
            })
            .try_create();

        match (created, expected) {
            (Ok(app), Some(expected)) => {
                assert_eq!(app.config().section::<DevtoolsConfig>().enabled, expected, "{value:?}");
            }
            (Err(error), None) => {
                let message = error.to_string();
                assert!(message.contains("`DEVTOOLS_ENABLED` is set to `maybe`"), "{message}");
                assert!(message.contains("expected `true` or `false`"), "{message}");
            }
            (created, _) => panic!("{value:?}: {:?}", created.err().map(|error| error.to_string())),
        }
    }
}

/// The key never shows in the configuration's debug output, in any build.
#[test]
fn the_key_stays_out_of_debug_output() {
    let key = "a-key-of-thirty-two-or-more-bytes-0123";
    let root = root("masked");
    let app = create(&root, &[("DEVTOOLS_KEY", key)]);

    let shown = format!("{:?}", app.config().section::<DevtoolsConfig>());

    assert!(!shown.contains(key), "{shown}");
    assert!(shown.contains("key: Some(DevtoolsKey([masked]))"), "{shown}");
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
impl laravel_rust_devtools::DevtoolsGate for Everyone {
    fn allows(&self, _request: &laravel::http::Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(true))
    }
}

/// What a test runs logs at `WARN`, on this thread, by message.
#[cfg(not(debug_assertions))]
#[derive(Clone, Default)]
struct Warnings(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

#[cfg(not(debug_assertions))]
impl Warnings {
    fn of<T>(&self, work: impl FnOnce() -> T) -> T {
        use tracing_subscriber::layer::SubscriberExt as _;

        let subscriber = tracing_subscriber::registry().with(self.clone());
        tracing::subscriber::with_default(subscriber, work)
    }

    fn logged(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

#[cfg(not(debug_assertions))]
impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Warnings {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        if *event.metadata().level() == tracing::Level::WARN {
            let mut message = String::new();
            event.record(&mut |field: &tracing::field::Field, value: &dyn std::fmt::Debug| {
                if field.name() == "message" {
                    message = format!("{value:?}");
                }
            });
            self.0.lock().unwrap().push(message);
        }
    }
}

/// A release build has nothing of the developer tools: not with `APP_ENV=local`, not for whom an
/// admitting gate lets in, and nothing to refuse when asked for them elsewhere. What asks for them
/// is ignored, and the log says so. `cargo test --release` runs it.
#[cfg(not(debug_assertions))]
#[test]
fn a_release_build_has_none_of_them() {
    if !alone!(a_release_build_has_none_of_them) {
        return;
    }
    let root = root("release");
    assert_eq!(serve(&create(&root, &[("APP_ENV", "local")])), Vec::<Value>::new());
    assert!(no_history(&root));
    assert!(!root.exists(), "nothing of the application was written");

    let app = create(&root, &[("APP_ENV", "production"), ("DEVTOOLS_ENABLED", "true")]);
    let local = create(&root, &[("APP_ENV", "local"), ("DEVTOOLS_KEY", "k")]);
    let admitted = create_with(
        &root,
        &[("APP_ENV", "local"), ("DEVTOOLS_LOCAL", "false")],
        DevtoolsServiceProvider::new().with_admitting_gate(Everyone),
    );
    let warnings = Warnings::default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    warnings.of(|| runtime.block_on(app.boot())).unwrap();
    let logged = warnings.logged();
    assert!(
        matches!(&*logged, [one] if one.starts_with("DEVTOOLS_ENABLED=true is ignored")),
        "{logged:?}"
    );
    // A key too short to start a debug build is never looked at, but its being set is logged.
    warnings.of(|| runtime.block_on(local.boot())).unwrap();
    let logged = warnings.logged();
    assert!(
        matches!(&*logged, [one] if one.starts_with("DEVTOOLS_KEY is ignored")),
        "{logged:?}"
    );
    warnings.of(|| runtime.block_on(admitted.boot())).unwrap();
    assert_eq!(warnings.logged(), Vec::<String>::new());

    runtime.block_on(async {
        // No routes and no headers.
        local.get("/_devtools/api/traces").await.assert_not_found();
        local.get("/_devtools/login").await.assert_not_found();
        local.get("/_devtools").await.assert_not_found();
        local.get("/_devtools/panel.js").await.assert_not_found();
        local.get("/orders").await.assert_header_missing("x-devtools-trace");
        admitted.get("/_devtools/api/traces").await.assert_not_found();
        admitted.get("/_devtools").await.assert_not_found();
        admitted.get("/orders").await.assert_header_missing("x-devtools-trace");
    });
}

fn test_application() -> Application {
    crate::harness::configure().create()
}

/// The test application reaches its database in a fresh checkout, without a `.env` file or a
/// database server.
#[laravel::test(app = test_application)]
async fn the_test_application_queries_its_in_memory_database(_app: Application) -> laravel::Result<()> {
    laravel::db::query!("SELECT 1").statement().await?;

    Ok(())
}
