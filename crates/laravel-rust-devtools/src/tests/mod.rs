//! The crate's tests that run an application: the collector, the stores and the provider as an
//! application has them, and the developer tools' HTTP side.
//!
//! A test that installs something for the whole process, a subscriber or the application's logger,
//! runs in a process of its own: [`alone!`] starts the test binary again for that one test, and
//! fails when that process fails or runs no test.

#[cfg(debug_assertions)]
mod collector;
#[cfg(debug_assertions)]
mod error_text;
#[cfg(debug_assertions)]
mod file_store;
#[cfg(debug_assertions)]
mod global_subscriber;
#[cfg(debug_assertions)]
mod http;
#[cfg(debug_assertions)]
mod installed_logger;
#[cfg(debug_assertions)]
mod log_bridge;
mod provider;
#[cfg(debug_assertions)]
mod store_warnings;
#[cfg(debug_assertions)]
mod vendored;

use std::path::PathBuf;
use std::process::{Command, Output};

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;

/// The test a process runs on its own, in that process's environment.
const ALONE: &str = "LARAVEL_RUST_DEVTOOLS_TEST_ALONE";

/// The full name of the test function `$test` in the calling module, as the test binary knows it.
macro_rules! test_name {
    ($test:ident) => {
        $crate::tests::in_binary(concat!(module_path!(), "::", stringify!($test)))
    };
}

/// Whether this process is the one to run the test `$test` of the calling module. Otherwise this
/// runs it in a process of its own, fails when that process does, and is `false`.
macro_rules! alone {
    ($test:ident) => {
        $crate::tests::alone_as($crate::tests::test_name!($test))
    };
}

pub(crate) use {alone, test_name};

/// `path` without the crate's name, as the test binary names a test.
pub(crate) fn in_binary(path: &'static str) -> &'static str {
    path.split_once("::").map_or(path, |(_, test)| test)
}

/// Whether this process was started to run `test` alone.
pub(crate) fn is_alone(test: &str) -> bool {
    std::env::var(ALONE).is_ok_and(|alone| alone == test)
}

/// Run the test `test` in a new process of the test binary, with `envs` set, and what it gave.
pub(crate) fn child(test: &str, envs: &[(&str, &std::ffi::OsStr)]) -> Output {
    Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .env(ALONE, test)
        .envs(envs.iter().copied())
        .output()
        .unwrap()
}

/// See [`alone!`].
pub(crate) fn alone_as(test: &str) -> bool {
    if is_alone(test) {
        return true;
    }
    let run = child(test, &[]);
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success() && stdout.contains("1 passed"),
        "{test}:\n{stdout}\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    false
}

/// A test application on an in-memory SQLite database, so tests never depend on a local `.env`
/// or a running database server.
pub(crate) fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DB_CONNECTION", "sqlite"), ("DATABASE_URL", "sqlite::memory:")])
}

/// Where tests put their files: under the crate's build output, not in the source tree.
pub(crate) fn scratch() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("laravel-rust-devtools-tests")
}
