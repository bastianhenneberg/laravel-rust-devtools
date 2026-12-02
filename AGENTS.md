# laravel-rust-devtools

An open-source Laravel for Rust package: a floating developer toolbar (app inspector + request
debugger) for any Laravel for Rust application. The crate is meant to be read and reused by others,
so it is held to library standards, not application standards.

## Layout

- `crates/laravel-rust-devtools/` — the published crate.
- `playground/` — a Laravel for Rust application (Inertia + React) that installs the crate. It is
  where the crate is built, linted, tested and looked at. Not published.
- `.agents/skills/` — the framework's skills (from `laravel new --rust`) and `rust-best-practices`.

## Commands

- Lint: `cargo clippy --workspace --all-targets -- -D warnings` (the crate only builds together with
  an app that picks a database driver, so always `--workspace`).
- Test: `cargo test --workspace`
- Format: `cargo fmt --all`
- Dependencies: `cargo deny check`
- Docs: `cargo doc -p laravel-rust-devtools --no-deps`
- Playground frontend: `npm run types:check`, `npm run check`, `npm run build` in `playground/`.
- No host dev server. The playground runs in the DevStack (`ai-brain-harness devstack start laravel-rust-devtools`).

## Rules for the crate

- Check the installed framework docs and source first (`writing-laravel-rust-apps` skill). Never guess
  Laravel for Rust APIs from Laravel for PHP.
- Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html), the
  [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/) and the
  `rust-best-practices` skill. The Laravel for Rust skills win for anything the framework covers.
- Lints live in `[workspace.lints]`: no `unsafe`, no `unwrap`/`expect`/`panic!` outside tests, clippy
  `pedantic`. The crate adds `missing_docs`, `unreachable_pub` and `missing_debug_implementations` in
  its `lib.rs`. Fix a lint rather than silencing it; when silencing is right, use `#[expect(..)]` with
  a reason.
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
- A visual E2E check in the playground (DevStack): desktop and 1170×2532, German and English, light
  and dark. Look at the screenshots yourself.
- A fresh reviewer checks each step against the rules above before the next step starts.
