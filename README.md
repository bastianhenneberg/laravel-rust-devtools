# Laravel for Rust DevTools

Developer tools for [Laravel for Rust](https://laravel.com/rust) applications.

> **Under construction.** Nothing is published yet, and the crate has no public API so far.

Planned: a floating toolbar for applications in development, with an inspector for the application
(routes, pages, schema, migrations, queues, feature flags, translations) and a debugger for each
request (timeline, queries, cache, outgoing HTTP, logs, Inertia props). It is meant to run only in
development: release builds are to contain none of it.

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
