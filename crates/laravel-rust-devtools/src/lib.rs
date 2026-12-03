//! Developer tools for [Laravel for Rust](https://laravel.com/rust) applications.
//!
//! **Under construction:** of the toolbar, only the pill is there, which shows each page's last
//! request. The plan: a floating toolbar for applications in development, with an inspector for the
//! application itself (routes, pages, schema, migrations, queues, feature flags, translations) and a
//! debugger for each request (timeline, queries, cache, outgoing HTTP, logs, Inertia props), built on
//! the spans the framework already emits.
//!
//! An application registers the [`DevtoolsServiceProvider`]. In local development only, as
//! [`DevtoolsConfig`] allows, it records each request, console command, queued job, scheduled task,
//! workflow step and tick as a trace into `storage/devtools`, which the application's processes
//! share, marks each page with its trace for whoever may see the developer tools, adds the pill's
//! script to their pages, and serves the traces under `/_devtools/api`. A [`DevtoolsGate`] decides
//! who that is, beyond the provider's own rules. These three are the crate's whole API.
#![warn(
    missing_docs,
    unreachable_pub,
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    rustdoc::missing_crate_level_docs
)]

#[cfg(debug_assertions)]
mod collector;
#[cfg(debug_assertions)]
mod file_store;
mod gate;
#[cfg(debug_assertions)]
mod http;
mod provider;
#[cfg(debug_assertions)]
mod store;
#[cfg(test)]
mod tests;
#[cfg(debug_assertions)]
mod trace;

pub use gate::DevtoolsGate;
pub use provider::{DevtoolsConfig, DevtoolsServiceProvider};
