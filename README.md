# Laravel for Rust DevTools

Developer tools for [Laravel for Rust](https://laravel.com/rust) applications.

> **Under construction.** Nothing is published yet. What exists so far records requests, jobs
> and commands; the toolbar that shows them comes next.
>
> Deutsch: [README.de.md](README.de.md)

Planned: a floating toolbar for applications in development, with an inspector for the application
(routes, pages, schema, migrations, queues, feature flags, translations) and a debugger for each
request (timeline, queries, cache, outgoing HTTP, logs, Inertia props). It is meant to run only in
development: release builds are to contain none of it.

## Installing

Nothing is published yet: add the crate from a checkout, as a path dependency, and register its
service provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_rust_devtools::DevtoolsServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(DevtoolsServiceProvider);
    })
```

The developer tools run only in a build with debug assertions, such as `cargo run` and
`cargo build` by default, with `APP_ENV=local`, and unless `DEVTOOLS_ENABLED=false`. There they record each request, console command, queued job and
scheduled task into `storage/devtools`, which every process of the application shares. Add it to
the application's `.gitignore`:

```gitignore
/storage/devtools
```

Everywhere else the provider adds nothing: not in the application's tests, and not in a build
without debug assertions, such as `cargo build --release` by default, which contains none of the
developer tools. What decides is `debug-assertions`, not the profile's name: a profile that turns
them on, release or not, compiles the developer tools in, and then only `APP_ENV=local` keeps them
off.

| Variable | Default | What it does |
| --- | --- | --- |
| `DEVTOOLS_ENABLED` | unset | `false` turns the developer tools off. `true` asks for them: a build with debug assertions that runs with any `APP_ENV` other than `local`, except in its tests, then refuses to start. A build without them has nothing to start, and ignores it. |
| `DEVTOOLS_ERROR_TEXT` | `false` | Records what errors say, which may quote a value. Everyone who can read the traces sees those texts, through the toolbar and through the MCP server alike. |

A server stopped with Ctrl+C loses the traces of requests that weren't written yet.

## Repository layout

| Path | What it is |
| --- | --- |
| `crates/laravel-rust-devtools` | The crate applications install. Its tests run against a minimal application in `tests/common`. |

## Developing

```shell
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
cargo package -p laravel-rust-devtools --locked
```

Tests use an in-memory SQLite database and need no `.env` file or database server.

## License

MIT, see [LICENSE](LICENSE).
