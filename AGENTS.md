# laravel-rust-devtools

An open-source Laravel for Rust package: developer tools for applications in development, a pill on
each page with its last request and a panel with the history of the application's work. The crate is
meant to be read and reused by others, so it is held to library standards, not application
standards. It follows the `laravel-rust-packages` pattern of all our packages, with the deviations
listed below.

## Layout

- `crates/laravel-rust-devtools/` — the published crate. Tests of the public API are in
  `tests/devtools/` (one test binary: `main.rs`, the harness in `harness.rs`, the HTTP test
  application in `app.rs`). Tests that need the crate's inner workings, such as a history written
  straight into the store, are in `src/tests/` and the modules' own tests; they share the harness
  through `#[path]` modules in `lib.rs`. A test that installs a subscriber or the logger runs in a
  process of its own (`alone!`). Tests run on in-memory SQLite and need no `.env` or database server.
- `frontend/` — the pill's TypeScript and the panel's React, built with Vite into the crate's `dist/`,
  which is checked in, and their Playwright tests.
- `docs/images/` — the README's screenshots, taken by `frontend/tests/panel-screens.spec.ts`.
- `.agents/skills/` — agent skills (see Skills below).

## Deviations from the package pattern

- A workspace (`crates/`, `frontend/`) instead of the crate at the root: the toolbar is bundled by a
  Vite build of its own. The crate's `readme` is the repository's `README.md`, so GitHub and
  crates.io show the same text.
- A prebuilt bundle instead of a `devtools:ui` command, with the licenses of what it bundles.
- No feature flag: `.env` and debug builds are the lock, so the developer tools are never on in
  production. Who sees them is the application's decision, through `DevtoolsGate`.
- A Release build job checks that a release build has none of the developer tools. No Postgres:
  tests run on in-memory SQLite.

The crate has no features, so the Rust job already checks the core alone, as the pattern asks.

## Commands

- Lint: `cargo clippy --workspace --all-targets --locked -- -D warnings`
- Test: `cargo test --workspace --locked`, and the release build with `--release`
- Format: `cargo fmt --all`
- Docs: `RUSTDOCFLAGS="-D warnings" cargo doc -p laravel-rust-devtools --no-deps --locked`
- Package: `cargo package -p laravel-rust-devtools --locked` (builds the crate on its own, as crates.io
  will; it never needs a database driver)
- Frontend (in `frontend/`): `npm ci`, `npm run check` (types, oxfmt, oxlint; `npm run fmt` formats),
  `npm run build` (the launcher, the panel and `THIRD-PARTY-LICENSES.txt` into the crate's `dist/`,
  which must match the build), `npx playwright test` (serves its own pages, no server), `npm audit`.
- Dependencies: `cargo deny check`; `scripts/deny-like-ci.sh` runs it as CI does (needs Docker).
- CI's Rust: `scripts/rust-like-ci.sh` runs the Rust and Release build jobs with the Rust CI pins
  (`.github/rust-version`), in Docker; a newer clippy finds more than an older one. Run it on a clean
  checkout: `cargo package` refuses uncommitted changes.
- Oldest framework: CI's `laravel-rust minimum` job lints and tests with the oldest laravel-rust
  `Cargo.toml` allows.

## Skills

Load the relevant skill under `.agents/skills/` (Claude Code finds them through `.claude/skills`;
`skills-lock.json` pins the ones installed with `npx skills add`):

- `writing-laravel-rust-apps` — locating the version-matched framework docs (`scripts/docs-path.mjs`),
  structure and Rust style. Never guess a Laravel for Rust API from Laravel for PHP.
- `auth-and-authorization`, `database-and-models`, `queues-and-workflows`, `validation-and-input`,
  `inertia-frontend`, `testing-laravel-rust-apps` — the framework parts this crate builds on.
- `upgrading-laravel-rust` — raising laravel-rust to a new release, with the upgrade guide its docs bring.
- `ai-sdk` — agents, tools and embeddings with `laravel::ai`; this crate uses none of it so far.
- `rust-best-practices` — general Rust: borrowing, errors, clippy, docs.
- `shadcn` — shadcn/ui components and tokens for the panel. Loading it runs
  `npx shadcn@latest info --json` (read-only), and it may run `npx shadcn@latest` commands.
- `vercel-react-best-practices` — React performance rules for the panel.

When skills disagree, the Laravel for Rust skills win for anything the framework covers.

## Rules for the crate

- Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html) and the
  [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/). The public API reads like
  Laravel's: names say the effect, no boolean arguments, every public item documented with an example
  that compiles.
- Lints live in `[workspace.lints]` (the Pragmatic Rust Guidelines' set, plus: no `unsafe`, no
  `unwrap`/`expect`/`panic!`/`todo!` outside tests, no `#[allow]`); `lib.rs` adds `missing_docs`,
  `unreachable_pub`, `clippy::missing_errors_doc`, `clippy::must_use_candidate` and
  `rustdoc::missing_crate_level_docs`. Fix a lint rather than silencing it; when silencing is right,
  use `#[expect(.., reason = "..")]`.
- Small public surface: `pub(crate)` wherever possible. Errors are `laravel::Result`; no panics in
  library code.
- The package knows nothing of an application's roles or login: who sees the developer tools, the
  application answers through `DevtoolsGate`.
- MSRV is `rust-version` in `Cargo.toml` and is checked in CI.
- Every new dependency is justified (license, maintenance, why the framework doesn't cover it) in a
  comment next to it; `cargo deny check` and `npm audit` stay green.
- No dead code, leftovers or comments that narrate the code; comments only for a non-obvious *why*.
- Semver: anything public (types, functions, routes, environment variables) changes only in a new
  minor version while the crate is 0.x, with a `CHANGELOG.md` entry that says what an application
  does about it.

## Product rules

- Development only: nothing of the toolbar is compiled into release builds, and debug builds turn it
  on only with `APP_ENV=local`. Safe defaults: values, bodies, headers and session contents stay off
  until explicitly enabled, and secrets are masked even then.
- Every visible text exists in German and English.
- The toolbar must not touch the host application: Shadow DOM for the launcher, an iframe for the
  panel, nothing in the host's bundle or styles.
- laravel-rust-debugbar exists as a separate project. Nothing is copied from it: no code, texts,
  styles or setting names.

## Definition of done

- Every route is tested: turned off, someone not let in, invalid input, success.
- A visual check of the pill and the panel in a running application: desktop and 1170×2532, German
  and English, light and dark. Look at the screenshots yourself.
- A fresh reviewer checks each change against the rules above before it is released.
