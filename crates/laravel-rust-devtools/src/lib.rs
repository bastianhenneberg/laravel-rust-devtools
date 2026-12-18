//! Developer tools for [Laravel for Rust](https://github.com/laravel/rust-framework) applications.
//!
//! This is a community package. It is not made, maintained or endorsed by Laravel.
//!
//! Early and moving with Laravel for Rust (0.x). A minor version can break your code; every break is listed in the
//! [CHANGELOG] with the steps to upgrade. Security fixes go to the latest minor version: report a vulnerability
//! privately as described in [SECURITY.md].
//!
//! [CHANGELOG]: https://github.com/bastianhenneberg/laravel-rust-devtools/blob/main/crates/laravel-rust-devtools/CHANGELOG.md
//! [SECURITY.md]: https://github.com/bastianhenneberg/laravel-rust-devtools/blob/main/SECURITY.md
//!
//! A floating toolbar for applications in development: a pill at the bottom of each page with its
//! last request, and a panel with the history of the application's requests, console commands,
//! queued jobs and scheduled tasks, each with its timeline, queries, log lines, outgoing HTTP,
//! cache, mail and errors, built on the spans the framework already emits. The sections below
//! describe what the panel shows and who sees it.
//!
//! An application registers the [`DevtoolsServiceProvider`]. In local development only, as
//! [`DevtoolsConfig`] allows, it records each request, console command, queued job, scheduled task,
//! workflow step and tick as a trace into `storage/devtools`, which the application's processes
//! share, marks each page with its trace for whoever may see the developer tools, adds the pill's
//! script to their pages, and serves the panel at `/_devtools` and the traces under
//! `/_devtools/api`. A [`DevtoolsGate`] decides who that is, beyond the provider's own rules or
//! besides them. These three, the types of the configuration's fields ([`DevtoolsKey`],
//! [`Enabled`] and its [`ParseEnabledError`]), and the switch that turns the developer tools off
//! for everyone, [`deactivate`], [`activate`] and [`is_active`], are the crate's whole API.
//!
//! Register the provider; here with a gate that narrows the developer tools to those logged in:
//!
//! ```
//! use laravel::http::Request;
//! use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};
//!
//! struct LoggedIn;
//!
//! impl DevtoolsGate for LoggedIn {
//!     async fn allows(&self, request: &Request) -> laravel::Result<bool> {
//!         request.authenticated().await
//!     }
//! }
//!
//! laravel::Application::configure().with_providers(|providers| {
//!     providers.add(DevtoolsServiceProvider::new().with_gate(LoggedIn));
//! });
//! ```
//!
//! Turn them off for everyone, such as while showing the application, and on again:
//!
//! ```no_run
//! # async fn example() -> laravel::Result<()> {
//! laravel_rust_devtools::deactivate().await?;
//! laravel_rust_devtools::activate().await?;
//! # Ok(())
//! # }
//! ```
//!
#![doc = include_str!("../docs/guide.md")]
#![warn(missing_docs, unreachable_pub, rustdoc::missing_crate_level_docs)]

#[cfg(debug_assertions)]
mod collector;
#[cfg(debug_assertions)]
mod file_store;
mod gate;
#[cfg(debug_assertions)]
mod http;
mod provider;
#[cfg(debug_assertions)]
mod redact;
// Only the collector, which release builds leave out, names the secret fields through it.
#[cfg(not(debug_assertions))]
use laravel_rust_support as _;
#[cfg(debug_assertions)]
mod store;
mod switch;
// The harness the public API's tests in `tests/devtools` run on, shared with the crate's own tests,
// which name the crate as those do.
#[cfg(all(test, debug_assertions))]
#[path = "../tests/devtools/app.rs"]
mod app;
#[cfg(all(test, debug_assertions))]
extern crate self as laravel_rust_devtools;
#[cfg(all(test, debug_assertions))]
#[path = "../tests/devtools/harness.rs"]
mod harness;
#[cfg(test)]
mod tests;
#[cfg(debug_assertions)]
mod trace;

pub use gate::DevtoolsGate;
pub use provider::{DevtoolsConfig, DevtoolsKey, DevtoolsServiceProvider, Enabled, ParseEnabledError};
pub use switch::{activate, deactivate, is_active};

// The README's examples need an application, so they compile without running.
#[doc = include_str!("../docs/readme-examples.md")]
#[cfg(doctest)]
struct ReadmeExamples;
