# Laravel Rust DevTools

Developer tools for [Laravel for Rust](https://github.com/laravel/rust-framework) applications: a request debugger in
a floating toolbar, for development only.

This is a community package. It is not made, maintained or endorsed by Laravel.

[![crates.io](https://img.shields.io/crates/v/laravel-rust-devtools.svg)](https://crates.io/crates/laravel-rust-devtools)
[![docs.rs](https://img.shields.io/docsrs/laravel-rust-devtools)](https://docs.rs/laravel-rust-devtools)
[![CI](https://github.com/bastianhenneberg/laravel-rust-devtools/actions/workflows/ci.yml/badge.svg)](https://github.com/bastianhenneberg/laravel-rust-devtools/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/crates/l/laravel-rust-devtools.svg)](LICENSE)

[Deutsch](README.de.md)

![The panel: the history on the left, a request's queries on the right, with a likely N+1 pointed out](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-devtools/main/docs/images/sql-en.png)

- **A pill on every page** with its last request: status, duration, queries, and what deserves a look.
- **A panel with the history** of requests, console commands, queued jobs and scheduled tasks, each with its
  timeline, queries, log lines, outgoing HTTP, cache, mail and errors.
- **Query hints**: duplicates, likely N+1, slow and failed queries.
- **Secrets masked** by field name and by shape, such as bearer tokens, passwords in URLs and API keys.
- **Development only.** It runs with debug assertions and `APP_ENV=local`; a release build contains none of it.
- **Only for you**: a browser on the application's machine, whoever enters a key, or whom your gate lets in.
- **No Node, no database tables**: the scripts are built into the crate, the history lives in files.

It goes with the [Inertia DevTools](https://laravel.com/inertia/docs/devtools) browser extension, which laravel-rust
0.5 supports with `INERTIA_DEVTOOLS_ENABLED=true`: the extension shows a visit's props, this panel what the server did
for it.

## Quick start

Laravel for Rust 0.5 · Rust 1.99. You need a debug build with `APP_ENV=local`, and with a database driver the
framework's `features` table (`laravel::feature::table!()`); no Node.

```sh
cargo add laravel-rust-devtools
echo /storage/devtools >> .gitignore
```

```rust
use laravel::Application;
use laravel_rust_devtools::DevtoolsServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(DevtoolsServiceProvider::new());
    })
```

Run the application with `cargo run` and open it on `localhost`: the pill is a tab on the right edge of each page,
and `Shift+Alt+D` hides and shows it. Behind a proxy or tunnel on the same machine, such as nginx, a dev proxy or
`ssh -L`, set `DEVTOOLS_LOCAL=false`: its requests look local too. The
[guide on docs.rs](https://docs.rs/laravel-rust-devtools) covers who gets in behind a proxy, gates, the switch, what a
trace records and the configuration.

## Status

Early and moving with Laravel for Rust (0.x). A minor version can break your code; every break is listed in the
[CHANGELOG](crates/laravel-rust-devtools/CHANGELOG.md) with the steps to upgrade. Security fixes go to the latest
minor version: report a vulnerability privately as described in [SECURITY.md](SECURITY.md).

## License

MIT, see [LICENSE](LICENSE).
