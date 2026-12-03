//! Developer tools for [Laravel for Rust](https://laravel.com/rust) applications.
//!
//! **Under construction:** of the toolbar, only the pill is there, which shows each page's last
//! request. The plan: a floating toolbar for applications in development, with an inspector for the
//! application itself (routes, pages, schema, migrations, queues, feature flags, translations) and a
//! debugger for each request (timeline, queries, cache, outgoing HTTP, logs, Inertia props), built on
//! the spans the framework already emits.
//!
//! What exists so far is the recording: a [`Collector`] turns each request, console command, queued
//! job, scheduled task, workflow step and tick into a [`Trace`], and keeps it in a [`Store`]: a
//! [`FileStore`], which the application's processes share, or a [`MemoryStore`]. An application
//! registers the [`DevtoolsServiceProvider`], which records into `storage/devtools` in local
//! development only, as [`DevtoolsConfig`] allows, marks each page with its trace for whoever may
//! see the developer tools, adds the pill's script to their pages, and serves the traces under
//! `/_devtools/api`. A [`DevtoolsGate`] decides who that is, beyond the provider's own rules.
#![warn(
    missing_docs,
    unreachable_pub,
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    rustdoc::missing_crate_level_docs
)]

mod collector;
mod file_store;
mod gate;
#[cfg(debug_assertions)]
mod http;
mod provider;
mod store;
#[cfg(test)]
mod tests;
mod trace;

pub use collector::{Collector, Limits};
pub use file_store::FileStore;
pub use gate::DevtoolsGate;
pub use provider::{DevtoolsConfig, DevtoolsServiceProvider};
pub use store::{MemoryStore, Store, StoreError};
pub use trace::{
    Dropped, Fields, Level, LogRecord, ParseTraceIdError, SpanKind, SpanRecord, Trace, TraceId, TraceKind, TraceSummary,
};
