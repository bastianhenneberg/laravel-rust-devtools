# laravel-rust-devtools

An open-source Laravel for Rust package: a floating developer toolbar (app inspector + request
debugger) for any Laravel for Rust application. The crate is meant to be read and reused by others,
so it is held to library standards, not application standards.

## Layout

- `crates/laravel-rust-devtools/` — the published crate.
- `playground/` — a Laravel for Rust application (Inertia + React) that installs the crate. It is
  where the crate is built, linted, tested and looked at. Not published.
- `.agents/skills/` — agent skills (see Skills below).

## Commands

- Lint: `cargo clippy --workspace --all-targets -- -D warnings` (the crate only builds together with
  an app that picks a database driver, so always `--workspace`).
- Test: `cargo test --workspace`
- Format: `cargo fmt --all`
- Dependencies: `cargo deny check`
- Docs: `cargo doc -p laravel-rust-devtools --no-deps`
- Playground frontend: `npm run types:check`, `npm run check`, `npm run build` in `playground/`.
- No host dev server. The playground runs in the DevStack (`ai-brain-harness devstack start laravel-rust-devtools`).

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
  `npx shadcn@latest info --json` (read-only project info).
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
