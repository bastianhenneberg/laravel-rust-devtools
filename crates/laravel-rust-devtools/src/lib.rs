//! Developer tools for [Laravel for Rust](https://laravel.com) applications.
//!
//! `laravel-rust-devtools` adds a floating toolbar to every page of an application in development:
//! an inspector for the application itself (routes, pages, schema, migrations, queues, feature flags,
//! translations) and a debugger for each request (timeline, queries, cache, outgoing HTTP, logs,
//! Inertia props). It collects what the framework already traces, so applications need no
//! instrumentation of their own.
//!
//! The crate is under construction; its public API is not available yet.
#![doc(html_root_url = "https://docs.rs/laravel-rust-devtools/0.1.0")]
#![warn(
    missing_docs,
    missing_debug_implementations,
    unreachable_pub,
    rustdoc::broken_intra_doc_links,
    rustdoc::missing_crate_level_docs
)]
