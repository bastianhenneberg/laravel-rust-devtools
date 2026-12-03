# laravel-rust-devtools

An open-source Laravel for Rust package: a floating developer toolbar (app inspector + request
debugger) for any Laravel for Rust application. The crate is meant to be read and reused by others,
so it is held to library standards, not application standards.

## Layout

- `crates/laravel-rust-devtools/` — the published crate. Its tests run against a minimal application
  (in-memory SQLite, no `.env`), as the framework's package guide recommends: the crate's inner
  workings in `src/tests` and the modules' own tests, where a test that installs a subscriber or
  the logger runs in a process of its own (`alone!`); only the public API in `tests/`. There is no example application and no DevStack in this repository: the
  toolbar is looked at in connect-manager-rust, which installs it as a Git dependency pinned to a
  commit of this repository (`rev`).
- `.agents/skills/` — agent skills (see Skills below).

## Commands

- Lint: `cargo clippy --workspace --all-targets --locked -- -D warnings`
- Test: `cargo test --workspace --locked`
- Format: `cargo fmt --all`
- Dependencies: `cargo deny check`; `scripts/deny-like-ci.sh` runs it as CI does, in the pinned
  cargo-deny-action's image with its toolchain and a fresh advisory database (needs Docker).
- CI's Rust: `scripts/rust-like-ci.sh` runs the steps of the Rust and Release build jobs with the Rust
  CI pins (`.github/rust-version`), in Docker; the local toolchain may be older,
  and a newer clippy finds more. Part of every full run, next to the local toolchain. Run it on a
  clean checkout: `cargo package` refuses uncommitted changes.
- Oldest framework: CI's `laravel-rust minimum` job lints and tests with the oldest laravel-rust
  `Cargo.toml` allows (`cargo update -p laravel-rust --precise <minimum>`). Locally in a clone of its own,
  with `CARGO_BUILD_BUILD_DIR` set, since it changes `Cargo.lock`.
- Docs: `RUSTDOCFLAGS="-D warnings" cargo doc -p laravel-rust-devtools --no-deps --locked`
- Package: `cargo package -p laravel-rust-devtools --locked` (builds the crate on its own, as
  crates.io will; it must never need a database driver to compile).
- Frontend (in `frontend/`): `npm ci`, `npm run check` (types, oxfmt, oxlint; `npm run fmt`
  formats), `npm run build` (type check, then the launcher, the panel and `THIRD-PARTY-LICENSES.txt`,
  the licences of the packages bundled into them, into `crates/laravel-rust-devtools/dist`, which is
  checked in and must match the build), `npx playwright
  test` (serves its own pages, no server), `npm audit`.
- No host dev server.
- `.cargo/config.toml` puts intermediate builds in `~/.cargo/build/laravel-rust`, which every clone
  and worktree of this repository, and connect-manager-rust, share; `CARGO_TARGET_DIR` doesn't
  change that. For a run of its own, such as a review in a fresh clone, set
  `CARGO_BUILD_BUILD_DIR` too.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas (Claude Code finds them
through `.claude/skills`; `skills-lock.json` pins the ones installed with `npx skills add`):

- `writing-laravel-rust-apps` — Locating version-matched framework docs
  (`scripts/docs-path.sh`), application structure, handlers, and Rust style.
- `database-and-models` — Models, typed queries, relationships, migrations, schema builder, factories.
- `validation-and-input` — Typed request bodies, query structs, authorization hooks, custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, policies, permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, scheduled tasks.
- `testing-laravel-rust-apps` — Feature tests, database/factory setup, fakes, testing jobs directly.
- `inertia-frontend` — Inertia v3 + React + TypeScript pages, shared props, Vite Plus assets.
- `rust-best-practices` — General Rust (Apollo GraphQL's handbook): borrowing, errors, clippy, docs.
- `shadcn` — shadcn/ui components and tokens for the panel. Loading it runs
  `npx shadcn@latest info --json` (read-only project info), and it may run `npx shadcn@latest`
  commands without asking. The version is not pinned; Bastian accepted that risk (02.12.2026).
- `vercel-react-best-practices` — React performance rules for the panel and the client adapter.
- `rust-mcp-server-generator` — Reference for the `rmcp` MCP server (step 21d only). Its "Ask the user"
  part does not apply, and its templates are outdated (rmcp 0.8, `anyhow`, edition 2021): the plan's
  choices win — current `rmcp`, stdio only, behind the `mcp` feature, own error types.

When skills disagree, the Laravel for Rust skills win for anything the framework covers;
`rust-best-practices` and the guidelines below cover plain Rust beyond that. These skills apply to
every agent working here, reviewers included.

## Rules for the crate

- Check the installed framework docs and source first (`writing-laravel-rust-apps` skill). Never guess
  Laravel for Rust APIs from Laravel for PHP.
- Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html), the
  [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/) and the
  `rust-best-practices` skill. The Laravel for Rust skills win for anything the framework covers.
- Lints live in `[workspace.lints]` (the Pragmatic Rust Guidelines' set from M-STATIC-VERIFICATION,
  plus: no `unsafe`, no `unwrap`/`expect`/`panic!`/`todo!` outside tests, no `#[allow]`). The crate
  adds `missing_docs`, `unreachable_pub`, `clippy::missing_errors_doc`,
  `clippy::must_use_candidate` and `rustdoc::missing_crate_level_docs` in its `lib.rs`;
  `clippy.toml` lets tests `unwrap`. Fix a lint rather than silencing it; when silencing is right,
  use `#[expect(.., reason = "..")]`.
- The guidelines' other tools, and why CI doesn't run them yet: `miri` checks `unsafe` code, and
  `unsafe` is forbidden. `cargo-hack` checks feature combinations, and the crate has no features:
  it joins CI with the first one (`cargo hack check --feature-powerset`). `cargo-udeps` needs a
  nightly toolchain and the crate has a handful of dependencies: it, or `cargo-machete`, joins once
  they grow. `cargo-audit` reads the same RustSec database as `cargo deny check advisories`.
- Small public surface: `pub(crate)` wherever possible, `#[non_exhaustive]` where growth is expected,
  every public item documented with an example that compiles (doctest).
- Own error types, never `String` errors. No panics in library code.
- Cargo features are additive. No database driver is a default feature.
- MSRV is `rust-version` in `Cargo.toml` (1.99, the framework's minimum) and is checked in CI.
- Every new dependency is justified (license, maintenance, why the framework doesn't cover it);
  `cargo deny check` stays green.
- No dead code, leftovers or comments that narrate the code; comments only for a non-obvious *why*.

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

- Every endpoint is tested: disabled, foreign network, invalid input, success.
- A visual E2E check in connect-manager-rust's DevStack, by its E2E rules: desktop and 1170×2532,
  German and English, light and dark. Look at the screenshots yourself.
- A fresh reviewer checks each step against the rules above before the next step starts.
