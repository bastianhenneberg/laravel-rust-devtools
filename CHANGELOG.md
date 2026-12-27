# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/).

## 0.10.0 – 2026-12-27

The crate runs on `laravel-rust` 0.7 and `laravel-rust-support` 0.3.

### Changed

- `GET /_devtools/api/traces/{id}/summary` answers `204` instead of `404` for a trace the history doesn't hold. The pill
  asks before the trace is written, and browsers logged each `404` as an error in the page's console. A `404` now means
  that the developer tools are closed, and the pill stops asking.

### Documentation

- The guide says that `X-Forwarded-For` has to be among the headers of `trust_forwarded_headers`, new in laravel-rust 0.7,
  where a trusted proxy on the application's own machine is to be told from a local browser.

### Upgrading

This release requires laravel-rust 0.7. Upgrade the application to laravel-rust 0.7 first, as its `docs/upgrade.md`
describes, and raise this dependency to `0.10` in the same step: an application on laravel-rust 0.7 can't use a crate
built for 0.5.

Nothing else changes in the application, unless code of yours reads the summary's address. The crate has no tables of
its own and no `:ui` command, and its route parameters keep their names.

## 0.9.1 – 2026-12-24

### Changed

- The login page works out the /64 of an IPv6 address itself instead of through `laravel-rust-support`. Whom it counts
  stays the same: the address the connection comes from, whatever client a proxy names.
- The crate builds on laravel-rust-support 0.2. None of its types are part of the crate's API.

### Documentation

- The guide says that wrong keys from an IPv6 address count for its whole /64.

### Upgrading

Nothing to change.

## 0.9.0 – 2026-12-23

The crate runs on `laravel-rust` 0.5. Nothing else changes: the pill, the panel and what they record stay the same.

### Upgrading

This release requires laravel-rust 0.5. Upgrade the application to laravel-rust 0.5 first, as its `docs/upgrade.md`
describes, and raise this dependency to `0.9` in the same step: an application on laravel-rust 0.5 can't use a crate
built for 0.4. Nothing else changes in the application.

## 0.8.5 – 2026-12-22

### Fixed

- In a wide window the pill no longer covers the page's fields and buttons. At the bottom of the window every field of a
  long page scrolled beneath it; it now begins on the right edge, folded as a tab of 16 by 44 pixels inside the margin a
  page keeps there, as on a phone. The pointer or the keyboard (`Tab` reaches it first) unfolds it, and its logo opens
  the panel as before. Dragged to the upper or lower edge, it stays there at full length. On either side it keeps clear
  of a scrollbar that takes room.
- The browser keeps the pill's place under a new key, so a place kept before, mostly the old default at the bottom, is
  forgotten once, a hidden pill included. Nothing to do for an application.

## 0.8.4 – 2026-12-22

### Fixed

- On a phone the pill no longer covers the page's fields and buttons: it begins folded, as a tab of 16 by 44 pixels on
  the window's edge, inside the margin a page keeps there, and unfolded it stays on that edge. A tap on the tab opens
  the panel as before. Nothing to do for an application.

## 0.8.3 – 2026-12-21

### Fixed

- Clearing the store leaves a temporary file alone whose process ID starts with a zero, such as `.<id>.json.07.tmp`:
  the store never writes one, so it is someone else's.

### Changed

- The panel is built with lucide-react 1.94, radix-ui 1.9.1 and TypeScript 7.1.2.

## 0.8.2 – 2026-12-18

### Documentation

- The README is short: what the package does, a quick start and its status, with a note at the top that this is a
  community package, not made by Laravel. The reference moved to the guide on docs.rs (`docs/guide.md`, the crate
  documentation), whose examples compile as doctests.
- The crate metadata links the documentation and says it is a community package.
- The quick start first names what the package needs, with Laravel for Rust 0.4 and Rust 1.99, and its steps run in
  the order shown.

## 0.8.1 – 2026-12-18

### Documentation

- The crate's documentation has examples: registering the provider with a gate, and the switch.
- The README says that `storage/devtools` belongs to the package alone, and which names it removes there.

### Fixed

- The history removes only the names it writes itself: `<id>.json`, `<id>.summary.json` and, while one of them is
  written, `.<id>.json.<pid>.tmp` and `.<id>.summary.json.<pid>.tmp`, the ID in 32 lowercase hexadecimal digits. Before,
  it took an ID in uppercase too, and any hidden name that started with 32 hexadecimal digits and ended in `.tmp`, such
  as `.<id>-mine.tmp`, which it removed a minute after it was last written.

## 0.8.0 – 2026-12-17

### Upgrading from 0.7

Replace `DevtoolsServiceProvider::is_active(config)`, deprecated since 0.6.2, with
`DevtoolsServiceProvider::runs_with(config)`, which answers the same. Nothing else changes in how you use the crate.

### Removed

- `DevtoolsServiceProvider::is_active`, the name of `runs_with` before 0.6.2, as 0.6.2 announced.

### Security

- A URL in the password of a URL, as anyone can send in a request's path without logging in, no longer makes a debug
  build abort the request with a panic while it masks the passwords: masks that overlap are joined, and every password
  in it is masked, the inner one with the outer. 0.7.0 and before are affected.
- A bearer token or Basic credentials after their scheme written twice, as in `Authorization: Bearer Bearer <token>`,
  are masked in a log line or an error's text like any other. 0.7.0 and before showed them.

### Fixed

- A `devtools_key` or `devtools_device` cookie whose time lies so far in the past that its age overflows is refused
  like any other foreign cookie. A debug build used to panic on it and answer `500`, before any key was checked.
- The traces under `/_devtools/api` are sent with `Cache-Control: no-store`, so that neither the browser nor a proxy
  keeps their paths, queries and log lines.

### Documentation

- The crate's documentation names every type of its public API, also those of the configuration's fields.

## 0.7.0 – 2026-12-17

The crate runs on laravel-rust 0.4, which carries a fix for several request and WebSocket memory amplification paths.

### Upgrading from 0.6

Upgrade the application to laravel-rust 0.4 first, as its `docs/upgrade.md` describes, and raise this dependency to
`0.7` in the same step: the earlier releases of this crate need laravel-rust 0.3 or older. Nothing else changes in how
you use it.

### Changed

- Requires laravel-rust 0.4.
- The panel is built with radix-ui 1.9.0 and vite 8.4.4.
- A test that records on its own thread sees everything that thread logs, also a line another test reached first.

### Fixed

- `cargo test --doc` passes on the published crate: the README's examples, which the doctests compile, are now part of
  the package instead of a file outside it.

### Documentation

- The README says how the panel goes with the Inertia DevTools browser extension that laravel-rust 0.4 supports.

## 0.6.3 – 2026-12-16

### Changed

- The panel is built with radix-ui 1.8.4 and lucide-react 1.93.0.

### Documentation

- The README shows only the code of its examples. They compile as doctests from `docs/readme-examples.md`, with what
  they need around them in lines rustdoc hides, and `tests/readme.rs` keeps both READMEs showing the same code.
- The deprecated `DevtoolsServiceProvider::is_active` says why it was renamed, and the docs keep to American spelling.

## 0.6.2 – 2026-12-13

### Upgrading

Nothing to do. `DevtoolsServiceProvider::is_active(config)` is now `DevtoolsServiceProvider::runs_with(config)`;
the old name still works and warns as deprecated until the next minor release.

### Changed

- `DevtoolsServiceProvider::runs_with(config)` says whether the developer tools run with a configuration. Its old
  name, `is_active`, read like the switch `laravel_rust_devtools::is_active()`, which says something else.
- Wrong keys at `/_devtools/login` are counted for an IPv6 client by its /64, as every other limit of this author's
  packages counts: whoever has one address of a /64 has all of them, and each would have brought five new tries.
- A process that can't read the switch as it starts, as `key:generate` or the first `migrate` on a new installation,
  before the database or its table exists, writes that at `debug`, not as a warning. A read after the start that
  fails still warns.
- The README's examples compile as doctests, and it writes "license" as the rest of the crate does, as do the
  notices of the bundled code.
- The key is compared through `laravel-rust-support`'s `sha256_hex` and `same_hash`; `subtle` is no longer a
  dependency of its own. Builders only the tests use are kept in the tests.
- CI checks with `cargo shear` that no dependency and no source file goes unused.

### Deprecated

- `DevtoolsServiceProvider::is_active(config)`: use `DevtoolsServiceProvider::runs_with(config)`.

## 0.6.1 – 2026-12-12

### Changed

- An API key with the prefix its service gives it is masked in every text, the prefix kept: GitHub's and GitLab's
  tokens (`ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_`, `github_pat_`, `glpat-`), Stripe's secret, restricted and webhook
  signing keys (`sk_live_`, `sk_test_`, `sk_prod_`, `rk_live_`, `rk_test_`, `rk_prod_`, `whsec_`), AWS access key IDs
  (`AKIA`, `ASIA`, `ABIA`, `ACCA`), Slack's tokens (`xoxb-`, `xoxp-`, `xoxa-`, `xoxr-`, `xoxs-`, `xoxe-`, `xapp-`),
  Google's API keys (`AIza`), npm's and Hugging Face's tokens (`npm_`, `hf_`) and OpenAI's and Anthropic's keys
  (`sk-proj-`, `sk-svcacct-`, `sk-admin-`, `sk-ant-`). Only at the start of a word, also one right after an encoded
  (`%3D`) or escaped (`\n`) character, and only as long as the service's keys are, so `my_ghp_x` or `AKIA` alone stay
  as written.
- A request's path is recorded without the segments that look like a token: a run of at least 16 letters and digits
  holding both, such as a password reset's token in `/reset-password/{token}`. The trace's name, its `path` and
  `url.path` and the line that ends the request show the path as masked; its `route` keeps the pattern. A UUID, a
  number or a slug stays; an ID such as a ULID is masked too, and a token of letters or digits alone stays.

### Semver

A patch release: no function or type changes; more of what is recorded is masked.

## 0.6.0 – 2026-12-09

The crate runs on laravel-rust 0.3, whose own database drivers replace sqlx.

### Upgrading from 0.5

Upgrade the application to laravel-rust 0.3 first, as its `docs/upgrade.md` describes, and raise this
dependency to `0.6` in the same step: the earlier releases of this crate need laravel-rust 0.2 or 0.1.
Nothing else changes in how you use it.

### Changed

- Requires laravel-rust 0.3.
- The lines of the framework's new database drivers stay out of every trace, like those of `sqlx`
  before: `tokio_postgres` writes each statement with its parameters, such as a token's hash or an
  address, and `mysql_async`, with its `tracing` feature, a query's SQL. `mysql_common` and
  `rusqlite` stay out with them. Named with `with_crates`, they still stay out.
- A request from another site to the developer tools' routes is refused with the framework's `403`
  instead of `419`, as laravel-rust 0.3 answers a failed CSRF check.
- With an admitting gate, `POST /_devtools/logout` and `DELETE /_devtools/api/traces` no longer
  answer whom the gate turns away exactly as a path that doesn't exist: laravel-rust 0.3 answers
  such a path for these methods before any middleware, with an `Allow` header and no session. Their
  `404` still holds nothing of the developer tools, but tells that they are there. The README says
  so; every other route still answers like a path that doesn't exist.
- Which field names hold a secret comes from `laravel-rust-support`, the list the audit log, the MCP log and the
  monitor share. It masks everything the own list did, and more: `crypt`, `bearer`, `certificate` and `sessid`
  (`PHPSESSID`) anywhere in a name, whole words such as `pin`, `otp` and `jwt`, and a last word `key` or `code`
  (`privateKey`, `recovery_codes`, but not `primary_key` or `zip_code`). Such fields are now recorded as `[masked]`.
- A secret that shows by its shape is masked in every text too, a log line's message and a field with an ordinary
  name: the token after `Bearer `, the credentials after `Authorization: Basic `, a JSON Web Token (signed or
  encrypted), a private key in PEM and the password of a URL, also one with a raw `/` or `@`; a password with a raw
  space stays as written. The rest of the text stays as written (`postgres://app:[masked]@db/app`).

### Semver

A minor release: the framework's types are part of the public API, and they are those of
laravel-rust 0.3. Every function and its signature stay.

## 0.5.0 – 2026-12-09

### Added

- A switch for the whole installation: `deactivate()`, `activate()` and `is_active()`. Off, the
  developer tools are gone for everyone, on the application's machine, with the key and through an
  admitting gate alike: every path under `/_devtools`, the login page too, answers as one that
  doesn't exist, no page gets the pill, and nothing is recorded. The history stays. The switch is
  on until switched off, and is stored under `devtools` in the application's feature store. Each
  process reads it when it starts, with each request for the developer tools, while it knows them
  as off with a page at most every 30 seconds, after each queued job and before each scheduled
  task; the process that switches, with its next request, once what switched it has committed.
  Before,
  an application could only narrow or widen who sees them with a gate; an application whose own
  switch was an admitting gate left them open on its machine, and so to a proxy there, while the
  switch said off.
- Behind a proxy, a browser that entered the key once counts its wrong keys on its own. It gets a
  second cookie, `devtools_device`, as OWASP's device cookies do: signed like the key's cookie, for
  this purpose alone, valid for 30 days, sent only to the login page, letting no one in. Before,
  every browser behind a proxy shared the proxy's count, so five wrong keys from anyone there held
  everyone off for a minute.

### Upgrading from 0.4

- With the `database` feature store, the default when laravel-rust has a database driver, the
  application needs the `features` table: `laravel::feature::table!()` in a migration. A switch the
  store can't give counts as off, and the process logs a warning once, until it can read it again:
  without the table, the developer tools stay off until it exists. An application without a
  database uses the `memory` store and needs nothing.
- An application that kept a switch of its own under the name `devtools` now shares it with the
  developer tools: its stored value decides whether they are on. Remove its own `#[flag]` of that
  name and call the crate's functions instead.

## 0.4.1 – 2026-12-07

### Fixed

- No request of the developer tools becomes the page the session remembers. Before, the toolbar's
  call for a trace's summary after each page, the panel, its files and the login page did, so an
  application's `Redirect::back()` on a request without a `Referer`, such as from a page with
  `Referrer-Policy: no-referrer`, sent the browser to the toolbar's JSON or to the panel instead of
  back to the application's page; Inertia then showed its dialog for a plain JSON response. The
  developer tools now mark the `GET` and `HEAD` requests they let through to their routes with
  `Sec-Purpose: prefetch`, which the session doesn't remember. Of laravel-rust, only the session
  reads that mark: the answers, error pages and checks stay as they were. Whom an admitting gate
  turns away, the session still remembers on the route, as it remembers a path no route takes, so
  the page it goes back to doesn't tell a stranger which routes are there.

## 0.4.0 – 2026-12-05

### Changed

- `DevtoolsConfig::enabled` is an `Enabled`: `Auto` while `DEVTOOLS_ENABLED` is unset, `Off` for
  `false` and `Required` for `true`, instead of an `Option<bool>` whose `None`, `Some(false)` and
  `Some(true)` said the same. `DEVTOOLS_ENABLED` reads as before.
- `DevtoolsConfig::key` is an `Option<DevtoolsKey>` instead of an `Option<String>`. The key shows
  as `[masked]` in debug output and has no `Display`, so it can't reach a log line; an application
  that sets it in `src/app.rs` writes `DevtoolsKey::new(key)`. A build without debug assertions
  doesn't keep it.
- A build without debug assertions logs a warning each time it starts with `DEVTOOLS_ENABLED=true`
  or `DEVTOOLS_KEY` set, for every console command too: it has no developer tools, ignores both and
  starts, and the warning says to remove them from that environment. Before, it ignored them
  without a word.

### Upgrading from 0.3

- An application that reads `enabled` compares with `Enabled::Required` or `Enabled::Off` instead
  of `Some(true)` or `Some(false)`, and one that sets `key` writes `Some(DevtoolsKey::new(key))`.
  One that only sets the variables changes nothing.
- The key can't be read back: `DevtoolsKey` gives it to no one but the developer tools, and has no
  `PartialEq`, `Eq`, `Hash` or `Default`. Code that read `config.key` or compared it with a string
  keeps the key where it came from instead, such as its own setting or the environment.

## 0.3.4 – 2026-12-05

### Fixed

- On a phone, the pill no longer lies across the window when the browser keeps it on the upper or
  lower edge, from a wider window or from a version before 0.3.1: there it covered the bar and the
  buttons a page ends with. In a window narrower than 768 pixels it shows on the right edge instead,
  and dragged, it lands on the left or the right one. The edge the browser keeps stays, and counts
  again once the window is wide.
- A console command or a task run by `schedule:run` that waits for its trace no longer holds up the
  other tasks of its thread: on the multi-threaded runtime `Application::run` starts, they move to
  another thread while it waits. `schedule:run` runs its tasks side by side, and the wait took up to
  300 ms. On a current-thread runtime, as an application's tests run on, it still waits in place,
  also when that runtime entered a multi-threaded runtime's handle.
- A trace file in `storage/devtools` that isn't a trace, as one changed by hand, no longer makes
  `/_devtools/api/traces/{id}` and its summary answer `500`: they answer `404`, as for a trace the
  history doesn't keep, and the panel says it can't load it.

### Changed

- A query span in a trace says whether it begins or ends a transaction or a savepoint, in its new
  `boundary` field; the panel reads it instead of working it out again. In a trace written before,
  which has none, the panel's SQL view counts `BEGIN` and `COMMIT` among the statements; the
  history's counts, written with the trace, stay as they were.
- The login page takes its CSRF field from laravel-rust, and the access cookie's signature is
  checked with the HMAC's own constant-time comparison. Nothing changes for the application.

## 0.3.3 – 2026-12-05

### Fixed

- A thread no longer hangs when the value of a span's field writes a log line while it is
  formatted, such as a `Debug` that logs: the developer tools recorded the field while they held
  the trace, and the line waited for it on the same thread. They now record a span's fields first
  and take the trace afterwards, when a span starts and when a field is recorded later.
- A job, a workflow or a tick no longer holds a thread of the server or the queue worker while its
  trace is written: only a console command and a task run by `schedule:run`, whose process ends
  with them, still wait for it, up to two seconds.

## 0.3.2 – 2026-12-05

### Fixed

- The collapsed pill no longer squeezes its two buttons into a circle the size of one, which put the
  logo off its middle and left the arrow outside the pill: it is as long as the buttons it keeps,
  and each sits in the middle of its end. The pill a phone rests to, its logo alone, keeps the logo
  in its middle.

## 0.3.1 – 2026-12-04

### Fixed

- On a phone, the pill no longer covers the buttons a page ends with: in a window narrower than
  768 pixels it starts on the right edge instead of the lower one, and shows only its logo while it
  rests. A place the browser already keeps for it stays. On a touch screen, one tap on the resting
  logo opens the panel.
- In a pill on the left or right edge, the duration breaks onto a second line instead of running
  past the pill's edge.

### Changed

- The README follows the outline of the other Laravel Rust packages: requirements, six steps to
  install, the routes, Without Inertia, configuration and limitations. crates.io and GitHub show
  the same README, and the crate includes this changelog.

## 0.3.0 – 2026-12-04

### Changed

- Requires laravel-rust 0.2. An application on laravel-rust 0.1 stays on 0.2.1.

### Removed

- Reading a request's path written with `%`, as laravel-rust recorded it before 0.1.5.

## 0.2.1 – 2026-12-04

### Added

- `DevtoolsServiceProvider::is_active(config)` says whether the developer tools run, so that an
  application shows nothing of its own about them where they don't. In its tests,
  `DEVTOOLS_ENABLED=true` makes the answer `true`; without the provider, it is `false`.

### Fixed

- Whom the rules or a gate turn away gets `404` from every route of the developer tools, before any
  CSRF check: no `419` for clearing the history or logging out, and no `XSRF-TOKEN` cookie. Those
  let in still need the CSRF token, by the framework's default check, not one the application set in
  its place. The README shows the fallback that answers a path that doesn't exist alike.
- The pill keeps its distance from the window's edge while it rests, instead of sliding half off
  it, and from what the device covers there, such as a phone's home indicator: the pointer no
  longer moves it.

## 0.2.0 – 2026-12-04

### Added

- **Admitting gate**: `DevtoolsServiceProvider::with_admitting_gate(..)` lets the application's own
  users in without `DEVTOOLS_KEY`, for example its administrators behind a proxy; this machine and
  the key still let in. Whom it turns away gets the application's `404`, given a
  `route.fallback(async || laravel::abort(404))`; with `APP_DEBUG=true`, an error page names the
  route. A build without debug assertions drops the gate.

### Changed

- `Debug` names the gate's kind, `[narrowing]` or `[admitting]`.

## 0.1.0 – 2026-12-03

The first release: developer tools for Laravel for Rust applications, with a pill on each page, a
panel with the history of the application's work, and the recording behind them. The package grew
inside an application and moved into a repository of its own. It needs Laravel
for Rust 0.1.4 or later and Rust 1.99 or later.

### Added

- **Installation**: `DevtoolsServiceProvider::new()`, registered in `src/app.rs`. The developer
  tools run only in a build with debug assertions and with `APP_ENV=local`; everywhere else, the
  application's tests included, the provider adds nothing, and a build without debug assertions
  (Cargo's release profile by default) contains none of them. `DEVTOOLS_ENABLED=false` turns them
  off.
- **Recording**: each request, console command, queued job, scheduled task, workflow step and tick
  becomes a trace of its spans (queries, cache, Redis, outgoing HTTP, mail, SMS, nested work and the
  application's own) and its log lines, within 1 000 spans, 500 lines and 4 KiB per value. It covers
  the framework, the application's own crates and those it builds from a path; others are named
  with `with_crates(..)`.
- **Masking**: fields whose name suggests a secret are masked, and what the framework's errors say
  is recorded as `[masked]` unless `DEVTOOLS_ERROR_TEXT=true`. The content of mails, SMS and
  broadcasts stays out, as do the lines of libraries that carry values (`sqlx`, `lettre`,
  `aws_smithy_runtime`).
- **History**: the most recent 100 traces of all the application's processes, none older than 24
  hours, in `storage/devtools`, readable only by their owner and kept across restarts.
- **Pill**: each page's last request, with method, path, status, duration, queries and hints, also
  for `fetch`, `XMLHttpRequest` and Inertia's visits. It can be dragged to any edge, collapsed and
  hidden with `Shift+Alt+D`, and leaves the page's styles and fields alone, also under a
  `Content-Security-Policy`.
- **Panel**: the history, to filter by kind, search and narrow to traces with hints, and six views
  of a trace: overview, timeline, SQL (statements run more than once, likely N+1, slow and failed
  queries, transactions), logs, more (HTTP, cache, Redis, mail, SMS, nested work) and errors.
  **Copy for AI** puts a trace on the clipboard as Markdown, within 100,000 characters; **Export as
  JSON** saves it whole. The panel runs in a frame under its own `Content-Security-Policy`.
- **Access**: a browser on the application's own machine, or anyone who entered `DEVTOOLS_KEY` at
  `/_devtools/login` (a signed cookie for 12 hours, wrong keys rate-limited), and of those, whom a
  `DevtoolsGate` set with `with_gate(..)` allows. For anyone else, the paths under `/_devtools`
  don't exist, and pages carry no toolbar.
- **API**: `/_devtools/api/traces` lists, shows and clears the traces, and gives one trace's
  summary.
- German and English throughout, in a light, dark or system appearance.
