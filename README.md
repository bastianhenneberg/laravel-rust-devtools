# Laravel for Rust DevTools

Developer tools for [Laravel for Rust](https://laravel.com) applications: a floating toolbar with an
inspector for your application (routes, pages, schema, migrations, queues, feature flags,
translations) and a debugger for every request (timeline, queries, cache, outgoing HTTP, logs,
Inertia props).

> **Status:** under construction. Nothing is published yet.

It runs only in development: release builds contain none of it, and debug builds turn it on only
when `APP_ENV=local`.

## Repository layout

| Path | What it is |
| --- | --- |
| `crates/laravel-rust-devtools` | The crate applications install. |
| `playground` | An example application for developing and testing the crate. Not published. |

## Developing

```shell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

The playground uses SQLite by default (`playground/.env`); it also compiles the PostgreSQL driver so
both are tested.

## License

MIT, see [LICENSE](LICENSE).
