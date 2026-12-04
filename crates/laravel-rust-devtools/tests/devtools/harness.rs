//! What every test of the crate builds on: a test application, a place for its files, and a test
//! that runs in a process of its own.
//!
//! The crate's own tests in `src/tests` use this file too, so that the public API's tests here and
//! the inner workings' tests there share one harness.
//!
//! A test that installs something for the whole process, a subscriber or the application's logger,
//! runs in a process of its own: [`alone!`] starts the test binary again for that one test, and
//! fails when that process fails or runs no test.
// Test code: `clippy.toml`'s `allow-expect-in-tests` reaches a helper only inside `cfg(test)`.
#![cfg(test)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;

/// The test a process runs on its own, in that process's environment.
const ALONE: &str = "LARAVEL_RUST_DEVTOOLS_TEST_ALONE";

/// The full name of the test function `$test` in the calling module, as the test binary knows it.
macro_rules! test_name {
    ($test:ident) => {
        $crate::harness::in_binary(concat!(module_path!(), "::", stringify!($test)))
    };
}

/// Whether this process is the one to run the test `$test` of the calling module. Otherwise this
/// runs it in a process of its own, fails when that process does, and is `false`.
macro_rules! alone {
    ($test:ident) => {
        $crate::harness::alone_as($crate::harness::test_name!($test))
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

/// The root of a test's application, removed when the test ends, also when it fails.
pub(crate) struct Root(PathBuf);

impl Root {
    /// A root of its own for the test `name`, for this process.
    pub(crate) fn named(name: &str) -> Self {
        Self(scratch().join(format!("{name}-{}", std::process::id())))
    }
}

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
