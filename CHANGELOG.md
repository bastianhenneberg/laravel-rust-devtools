# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/).

## 0.1.0 – 2026-12-03

The first release: the pill, the panel and the recording behind them.

### Added

- `dist/THIRD-PARTY-LICENSES.txt` in the crate: the licences of the packages whose code the built
  files hold (React, Radix, Tailwind and others), written by the build from what it bundles; the
  panel's script names it in its first line.
- The pill's logo opens the panel, docked to the bottom of the window above the pill, or filling a
  window narrower than 768 pixels; its upper edge can be dragged or moved with the arrow keys, and
  the browser keeps its height. `Escape`, the panel's close button, the logo and `Shift+Alt+D` close
  it; collapsing the pill moved to a button of its own. The panel's frame is made the first time it
  opens. Launcher and panel talk through `postMessage` only with each other, on the page's own
  origin.
- The panel's history: every recorded trace, the newest first, with its kind, status, duration,
  queries and what deserves a look, to filter by kind, search and narrow to those with hints. It
  shows the trace of the page's newest response until another one is chosen, looks again with each
  response and every five seconds while it is open, and clears the history after asking, with the
  application's `XSRF-TOKEN`. Whom the developer tools no longer let in is told so, with the way
  to log in again.
- **Copy for AI** puts a trace on the clipboard as Markdown: what it was and how it ended, its
  timeline (the first 60 spans), its queries by statement with what stands out, what failed, the
  lines at `warn` or above (the first 30 of each), and the work's fields, masked as they were
  collected, within 100,000 characters: a longer one ends between two entries and says so. Every code block's
  fence is longer than any run of backticks in it, and a line break in a name, `\r` included, is a
  space in its inline code. Without a clipboard, as over plain HTTP, the panel
  says so. **Export as JSON** saves the trace exactly as the API gave it.
- More views of a trace in the panel. **SQL** lists the queries in the order they ran or by statement,
  marks a statement that ran more than once (as the history counts it), the same `SELECT` run three
  times or more inside the same span or in calls of the same function inside it (a likely N+1), slow queries (100 ms or more), failed ones with
  their `error.type`, and transactions with where they began, committed or rolled back. **Logs**
  filters the lines by level and text. **Errors** names the failed work, its failed spans and the
  lines written at `error`, and says how to record what the framework's errors say. **More** groups
  outgoing HTTP, cache, Redis, mail, SMS and nested work by kind, with what each worked on. Any of
  them opens a span in the timeline. The overview and the timeline point out time the work spent
  outside every span, and durations below a tenth of a millisecond read in microseconds.
- A trace in the panel: an overview of what ran and what was logged, by kind and level, what the
  trace left out, open spans and the work's own fields; and a timeline of its spans on one time axis,
  nested in the span around each, coloured and named by kind, open ones dashed, with its log lines as
  marks. A span shows its kind, target, start, duration, the span around it, its fields and the lines
  written in it. A trace file the panel can't trust is shown anyway: an index that points nowhere it
  may is counted and read as the work's own, and a value is shown as text, at most 4 096 characters
  and four levels deep. The timeline draws the collector's limit of 1 000 spans without paging.
- `GET /_devtools/api/traces/{id}/summary`, a trace's summary, which the pill now reads instead of
  the whole trace; like the history's list, it counts the whole work, also what a trace too large
  for its file left out. Summaries count the log lines at `warn` or above (`warnings`) and the statements
  that ran more than once (`repeated`), a transaction's `BEGIN`, `COMMIT`, `ROLLBACK`, `SAVEPOINT` and
  `RELEASE` not among them; a summary stored before reads with none.
- The panel's page at `/_devtools`, which the pill opens in a frame: its header, with
  German and English and a light, dark or system appearance that the browser keeps. It runs under a
  `Content-Security-Policy` of its own (only its own script and styles, no inline code, framed only
  by the application's own pages), with `X-Frame-Options: SAMEORIGIN`, and its script and styles are
  built from `frontend/` into the crate like the launcher.
- The developer tools' own requests, under `/_devtools`, are no longer recorded: the history keeps
  the application's work only, whether laravel-rust records a request's path as text (0.1.5) or
  with `%` (0.1.4).
- The pill: `/_devtools/launcher.js`, which the toolbar's script tag loads, shows each page's last
  request (method, path, status, duration, queries, hints) and follows `fetch`, `XMLHttpRequest`
  and Inertia's visits. It lives in a shadow root, can be dragged to any edge, collapsed and hidden
  (`Shift+Alt+D`), and speaks German or English. The script is built from `frontend/` into the
  crate and answers `304` to a browser that holds the same build. Under a
  `Content-Security-Policy` it keeps working: its styles need no `'unsafe-inline'`, and its script
  tag takes over the page's nonce. It leaves `Shift+Alt+D` to the page's fields and doesn't print.
- `DevtoolsServiceProvider::new()`, which an application registers to turn the developer tools
  on. They run only in a build with debug assertions and `APP_ENV=local`, recording into
  `storage/devtools`; everywhere else, in the application's tests too, the provider adds nothing,
  and a build without debug assertions (Cargo's release profile by default) contains none of it but `DevtoolsConfig`.
  `DevtoolsConfig` reads `DEVTOOLS_ENABLED` (`false` turns them off; `true` stops a build with
  debug assertions from starting with any other `APP_ENV`, except in the application's tests) and
  `DEVTOOLS_ERROR_TEXT` (records what errors say).
- Who sees the developer tools: a browser on the application's own machine (a loopback peer, with
  a `Host` header naming a loopback host, and no proxy header; `DEVTOOLS_LOCAL=false` turns this
  off), or anyone who entered `DEVTOOLS_KEY` (32 to 72 bytes) at `/_devtools/login`, which a
  cookie signed with `APP_KEY` remembers for 12 hours, with wrong keys limited for each address a
  connection comes from; and of those, whom a `DevtoolsGate` allows, if the application sets one
  with `DevtoolsServiceProvider::new().with_gate(..)`. For anyone the rules keep out, the paths
  under `/_devtools` don't exist: the rules are checked before routing, the session and the CSRF
  check, and the application answers such a request as it answers any path no route takes. Whom
  the gate turns away gets nothing the developer tools hold: `404`, `419` from the CSRF check, or
  for a method a route doesn't have `405` (`200` for `OPTIONS`) with `Allow`. A request with two `Host` headers, or whose target names another host than its `Host`
  header, isn't one from the application's machine.
- For whoever sees them, each response of the `web` routes names its trace in `x-devtools-trace`
  and its queries and duration in `Server-Timing`, and an HTML page gets the toolbar's script
  before `</body>`; downloads, streams, partial responses, compressed pages and pages over 5 MB stay as they
  are.
- `/_devtools/api/traces` lists the newest traces (filtered by `kind`, at most `limit`),
  `/_devtools/api/traces/{id}` shows one, and `DELETE /_devtools/api/traces` forgets them all
  but one another process is writing at that moment.
- The recording: each request, console command, queued job, scheduled task, workflow step and
  tick becomes a trace of its spans (queries, cache, Redis, outgoing HTTP, mail, the
  application's own) and log lines, within 1 000 spans, 500 lines and 4 KiB per value, with
  fields whose name suggests a secret masked (by name only: a message or an ordinary field is
  recorded as written). It records the framework, the application's own crates and the
  packages it builds from a path, and a crate Cargo downloaded only when it is named with
  `DevtoolsServiceProvider::new().with_crates(..)`. Libraries whose lines carry values (`sqlx`,
  `sqlx_*`, `lettre`, `aws_smithy_runtime`) stay out in any build, also when vendored or named. A
  mail's, SMS's or broadcast's content stays out. A span lasts until it was last left, also when
  a library, such as sqlx's SQLite worker, keeps it open longer; the trace marks a span that
  hadn't closed when it ended.
- What the framework's errors say, and every field named `error`, is recorded as `[masked]` by
  default, since it can quote a response body or a recipient: a trace keeps the error's kind,
  where it was raised and when. The places an error's text is masked are those of Laravel for
  Rust 0.1.4 and 0.1.5. `DEVTOOLS_ERROR_TEXT=true` records the text while looking for a bug. In the
  application's own lines, an error's text outside a field named `error` is recorded as written.
- The history in `storage/devtools` keeps the most recent traces of all the application's
  processes, so a queue worker's jobs show next to the requests and the history outlives a
  restart: a file per trace and one per summary, written atomically and readable only by their
  owner, on a thread of its own. It keeps 100 traces, none older than 24 hours, and trace files
  up to 2 MiB: a larger trace keeps the beginning of the work and leaves out its later spans and
  log lines, but not the work's own fields. When its writer can't keep up or has stopped, new
  traces are discarded, and the log says so once for each of the two reasons.
- The crate's API is `DevtoolsServiceProvider`, `DevtoolsConfig` and `DevtoolsGate`. How it
  records and keeps traces is its own: there is one way to install the developer tools, the
  provider, and a build without debug assertions contains none of the recording.

### Development

- The frontend is formatted with oxfmt, as connect-manager-rust's `vp fmt` does, and linted with
  oxlint (`npm run check`, also in CI). Both are MIT-licensed, maintained by the oxc project
  (releases every few weeks, the last on 30.11.2026), ship one native binary per platform and
  bring one more package, tinypool (MIT). Vite Plus itself, which runs them in
  connect-manager-rust, would replace Vite and bring Vitest and some 50 MB for these two tools.
