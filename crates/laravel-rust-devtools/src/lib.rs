//! Developer tools for [Laravel for Rust](https://laravel.com/rust) applications.
//!
//! **Under construction:** the crate has no public API yet. The plan: a floating toolbar for
//! applications in development, with an inspector for the application itself (routes, pages, schema,
//! migrations, queues, feature flags, translations) and a debugger for each request (timeline,
//! queries, cache, outgoing HTTP, logs, Inertia props), built on the spans the framework already
//! emits.
#![warn(
    missing_docs,
    unreachable_pub,
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    rustdoc::missing_crate_level_docs
)]
