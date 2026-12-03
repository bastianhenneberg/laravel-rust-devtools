# Laravel for Rust DevTools

Developer tools for [Laravel for Rust](https://laravel.com/rust) applications: a floating toolbar
for applications in development, with a pill that shows each page's last request and a panel with
the history of the application's work, each trace with its timeline, queries, log lines, outgoing
HTTP, cache, mail and errors.

This is a community package. It is not made, maintained or endorsed by Laravel.

What the crate does, how to install it and who sees it:
[crates/laravel-rust-devtools/README.md](crates/laravel-rust-devtools/README.md), the same text
crates.io shows. Deutsch: [README.de.md](README.de.md).

This page is about the repository.

## Repository layout

| Path | What it is |
| --- | --- |
| `crates/laravel-rust-devtools` | The crate applications install. Its tests run against a minimal application: the inner workings in `src/tests`, the public API in `tests`. |
| `frontend` | The pill's TypeScript and the panel's React, built with Vite into the crate's `dist`, and their Playwright tests. |
| `docs/images` | The READMEs' screenshots, taken by `frontend/tests/panel-screens.spec.ts` from its own data. |

## Developing

```shell
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
cargo package -p laravel-rust-devtools --locked
```

The pill's and the panel's files are built from `frontend/` into `crates/laravel-rust-devtools/dist`,
which is checked in. Its browser tests serve their own pages and need no server:

```shell
cd frontend
npm ci
npm run check   # types, formatting (oxfmt) and lints (oxlint); `npm run fmt` formats
npm run build   # the same bytes for the same lockfile
npx playwright test
```

Tests use an in-memory SQLite database and need no `.env` file or database server.

## License

MIT, see [LICENSE](LICENSE).
