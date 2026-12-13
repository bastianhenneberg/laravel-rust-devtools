# Laravel Rust DevTools

Developer tools for [Laravel for Rust](https://laravel.com/rust) applications: a pill at the bottom of
each page with its last request, and a panel with the history of the application's requests, console
commands, queued jobs and scheduled tasks, each with its timeline, queries, log lines, outgoing HTTP,
cache, mail and errors. It runs only in development: release builds contain none of it.

This is a community package. It is not made, maintained or endorsed by Laravel.
Deutsch: [README.de.md](https://github.com/bastianhenneberg/laravel-rust-devtools/blob/main/README.de.md)

**Early release.** This package is young, and its API may still change before 1.0. Versions follow semver: a change that breaks your code comes with a new minor version (0.x) and a note in CHANGELOG.md. It is already in use in a real application. Report vulnerabilities privately as described in [SECURITY.md](https://github.com/bastianhenneberg/laravel-rust-devtools/blob/main/SECURITY.md).

![The panel: the history on the left, a request's queries on the right, with a likely N+1 pointed out](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-devtools/main/docs/images/sql-en.png)

## Requirements

- laravel-rust 0.3 (an application on laravel-rust 0.2 stays on version 0.5 of this crate, one on 0.1 on
  version 0.2.1)
- Rust 1.99 or later
- No Node, and no database of its own: the history lives in files, and the pill's and the panel's
  scripts are built into the crate. The switch lives in the application's feature store (see
  [Migrate](#3-migrate)).
- The crate has no Cargo features.

## 1. Install

```shell
cargo add laravel-rust-devtools
```

The developer tools record into `storage/devtools`, which every process of the application shares.
Add it to the application's `.gitignore`:

```gitignore
/storage/devtools
```

There is no `devtools:ui` command: the pill and the panel are not pages of the application, and they
come built with the crate.

## 2. Register the provider

Register the service provider in `src/app.rs`. A new application's `src/app.rs` has no
`with_providers` yet: add it to the chain that starts with `Application::configure()`.

```rust,no_run
use laravel::Application;
use laravel_rust_devtools::DevtoolsServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(DevtoolsServiceProvider::new());
    })
# ;
```

## 3. Migrate

The history lives in files under `storage/devtools`, not in the database. The [switch](#switching-them-off)
lives in the application's feature store, under `devtools`: with the `database` store, the default
when laravel-rust has a database driver, the application needs the `features` table. If it has none
yet, add a migration with the framework's macro, and migrate:

```rust,no_run
// database/migrations/2026_01_01_000000_create_features_table.rs
laravel::feature::table!();
```

An application without a database uses the `memory` store and needs nothing; there the switch holds
until the process ends. A switch the store can't give, such as without the table, counts as off,
and the process logs a warning once, until it can read it again.

## 4. Connect users

The developer tools know nothing of the application's users or roles: the rules below and, if the
application sets one, its `DevtoolsGate` decide who sees them.

Whoever may see the developer tools gets, on each response of the `web` routes, an
`x-devtools-trace` header with the trace's ID and a `Server-Timing` header with its queries and
duration; an HTML page also gets the toolbar's script before `</body>`. Downloads, streamed
responses, partial responses, compressed pages and pages over 5 MB stay as they are. Everyone else gets none of it,
and to them the developer tools' own routes under `/_devtools` don't exist: before routing, the
session and the CSRF check, the developer tools decide by the rules below whether a request reaches
them, and any other request goes on as it came. The application answers it as it answers every
path no route takes, with its own fallback, cookies, CSRF check and `Allow` header. The routes
really live under `/_devtools-routes`, and a request for that path is sent on as unknown too: what
keeps strangers out is this decision, not a secret path. None of the developer tools' pages, files
or API calls becomes the page the session remembers, so `Redirect::back()` without a `Referer`
returns to the application's last page, never to the panel or the toolbar's JSON: the developer
tools mark the `GET` and `HEAD` requests they let through to their routes with
`Sec-Purpose: prefetch`, which the session doesn't remember, as it doesn't remember any prefetch.
Whom the gate turns away, the session treats as on a path no route takes.

- **A browser on the application's own machine** gets in: a request whose connection comes from a
  loopback address, with a `Host` header that names `localhost`, a name under it or a loopback
  address, and with none of the headers a proxy adds. A request without exactly one valid `Host`
  header doesn't, nor one whose target names another host (`GET http://example.com/…`), nor one through a proxy on another machine or in another container, such
  as in a Docker setup.

  A proxy or tunnel **on the same machine** that forwards to `127.0.0.1` or `localhost` can't be
  told from a local browser, though: nginx with `proxy_pass http://127.0.0.1:8000;`, which sends
  `Host: 127.0.0.1:8000` (and with `proxy_set_header Host $host;` lets the client from outside
  name the host itself, `localhost` included), a Vite or Node dev proxy, `ssh -L`, `socat`, `kubectl port-forward`.
  Its requests come from a loopback address, and the framework removes the `Forwarded` and
  `X-Forwarded-*` headers of a proxy the application doesn't trust before any middleware runs.
  Wherever such a proxy runs, set `DEVTOOLS_LOCAL=false`, so that only the key, or an admitting
  gate, lets anyone in. Or
  trust the proxy, `trust_proxies(["127.0.0.1"])`, and have it send `X-Forwarded-For` (in nginx,
  `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`): that header then stays and
  shuts its requests out.
- **Anyone else enters the key**, `DEVTOOLS_KEY`, once at `/_devtools/login`. The key never goes
  in a URL, and the cookie the browser keeps doesn't hold it: it holds when it was issued and an
  HMAC-SHA256 of that time and the key under `APP_KEY`, encrypted as well. It lets in for 12
  hours, which the application checks itself, is `HttpOnly`, sent only to the same site and, over
  HTTPS, only over HTTPS; a new key, or a new `APP_KEY`, logs everyone out. The page takes five
  wrong keys a minute from one address, the one the connection comes from, whatever client a
  proxy names. Behind a proxy, every client has the proxy's address, so a browser that entered the
  key once gets a second cookie, `devtools_device`, as OWASP's
  [device cookies](https://owasp.org/www-community/Slow_Down_Online_Guessing_Attacks_with_Device_Cookies)
  do: for 30 days its wrong keys count on their own, five a minute, and wrong keys from anyone else
  behind the proxy don't hold it off. That cookie lets no one in; it is signed like the key's
  cookie, for this purpose alone, sent only to the login page, and a new key or `APP_KEY` voids it.
  The page answers in German or English, whichever the browser lists first.
- **A narrowing gate** (`with_gate`), if the application sets one, has the last word, for example
  to let in only its administrators. It sees the request after the session has started, so it may
  ask who is logged in; a gate that fails counts as no. Whom it turns away gets an answer without
  anything the developer tools hold: `404`, before any CSRF check, or, for a method a route doesn't
  have, `405` and for `OPTIONS` `200`, each with `Allow`. The gate keeps their contents from
  someone the rules let in, on this machine or with the key, not the fact that they are there:

```rust,no_run
# #[derive(Clone)]
# struct User { is_admin: bool }
# impl laravel::auth::Authenticatable for User {
#     type Id = i64;
#     fn auth_id(&self) -> i64 { 0 }
#     fn auth_password(&self) -> Option<&laravel::hash::PasswordHash> { None }
#     fn remember_token(&self) -> Option<&str> { None }
# }
use laravel::http::Request;
use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};

struct Administrators;

impl DevtoolsGate for Administrators {
    async fn allows(&self, request: &Request) -> laravel::Result<bool> {
        let user: Option<User> = request.user().await?;
        Ok(user.is_some_and(|user| user.is_admin))
    }
}

# laravel::Application::configure().with_providers(|providers| {
providers.add(DevtoolsServiceProvider::new().with_gate(Administrators));
# });
```


## 5. What only your application knows

Whether its own users get in without the key, which downloaded crates to record, and whether it
shows anything of its own about the developer tools.

**An admitting gate** lets in on its own: whom it allows gets in besides those on this machine or
with the key, such as the application's administrators in a browser behind a proxy, without a
key. This machine and the key stay a second way in, whatever the gate says. Since the gate can
only be asked once the session has started, the developer tools' routes take everyone's requests
for the methods they have, and answer `404` to whom the gate turns away, before any CSRF check:
the answer the application gives a path that doesn't exist, as long as its `web` routes end with
a fallback that answers `404` without the CSRF check, which has nothing to protect there. Two
routes are the exception, `POST /_devtools/logout` and `DELETE /_devtools/api/traces`: since
laravel-rust 0.3 a path no route takes reaches the fallback only with `GET` and `HEAD`, and gets
for other methods the router's bare `404` with an `Allow` header and no session, while these two
answer after the session started, with its cookie and no `Allow`. From that, whom the gate turns
away can tell that the developer tools are there, but gets nothing they hold. With another
fallback, or none, the same holds for every route: a `404` with nothing of the developer tools,
whose cookies differ from those of a path that doesn't exist. With
`APP_DEBUG=true`, so does the error page of an error before the gate, or in it, such as a session
store that can't be reached: it names the route:

```rust,no_run
# use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};
# struct Administrators;
# impl DevtoolsGate for Administrators {
#     async fn allows(&self, _: &laravel::http::Request) -> laravel::Result<bool> { Ok(true) }
# }
use laravel::http::middleware::PreventRequestForgery;

# laravel::Application::configure().with_providers(|providers| {
providers.add(DevtoolsServiceProvider::new().with_admitting_gate(Administrators));
# }).with_routing(|routing, _| {
#     routing.web(|route| {

// At the end of src/routes/web.rs:
route
    .fallback(async || laravel::abort(404))
    .without_middleware::<PreventRequestForgery>();
#     });
# });
```

Those let in pass the framework's default CSRF check on the developer tools' routes, not one the
application set in its place, such as `origin_only`.

To record a crate Cargo downloaded, such as a package from crates.io, name it:

```rust,no_run
# use laravel_rust_devtools::DevtoolsServiceProvider;
# laravel::Application::configure().with_providers(|providers| {
providers.add(DevtoolsServiceProvider::new().with_crates(["laravel-rust-permissions"]));
# });
```

Its lines are then recorded by the same rules: masked by field name, and written as they are
otherwise. Name only crates whose lines don't carry values you wouldn't show everyone who can read
the traces. The libraries [What a trace records](#what-a-trace-records) names stay out even when
named.

An application that offers something of its own about the developer tools, such as a switch for
its gate, asks `DevtoolsServiceProvider::runs_with(config)` first, so that it shows nothing where
they don't run. In its tests, which never run them, `DEVTOOLS_ENABLED=true` makes the answer
`true`. Set it where the tests build the application, such as with `with_envs`, not in `.env`:
without a `.env.testing`, the tests read `.env`, and the answer would depend on the machine.

```rust,no_run
# use laravel_rust_devtools::DevtoolsServiceProvider;
# mod app {
#     pub fn configure() -> laravel::foundation::ApplicationBuilder { laravel::Application::configure() }
# }
// Where the application offers its switch:
if DevtoolsServiceProvider::runs_with(&laravel::config()) {
    // ...
}

// In tests/, where the tests build the application:
app::configure().with_envs([("DEVTOOLS_ENABLED", "true")])
# ;
```

## 6. Switch it on

The developer tools are a tool for development, not a module of the application, and must never be
on in production. They run only in a build with debug assertions,
such as `cargo run` and `cargo build` by default, with `APP_ENV=local`, and unless
`DEVTOOLS_ENABLED=false`. There they record each request, console command, queued job and scheduled
task.

Everywhere else the provider adds nothing: not in the application's tests, and not in a build
without debug assertions, such as `cargo build --release` by default, which contains none of the
developer tools: no recording, no routes, no toolbar, no script. Only `DevtoolsConfig` stays, with
the names of its settings, so that an application that sets them in `src/app.rs` builds either way.
Such a build starts even with `DEVTOOLS_ENABLED=true` or `DEVTOOLS_KEY` set, and logs a warning for
each time the application starts, so for every console command too, such as `schedule:run`
every minute: they are ignored, and the warning says where to remove them.
What decides is `debug-assertions`, not the profile's name: a profile that turns them on, release or
not, compiles the developer tools in, and then only `APP_ENV=local` keeps them off.

There is no menu item to hang in: the pill is on every page for whoever may see it, and
`Shift+Alt+D` hides and shows it.

### Switching them off

Where they run, the developer tools have one switch for the whole installation, on until switched
off. An application offers it where it keeps its other settings, in its own page or an MCP tool:

```rust,no_run
# async fn example() -> laravel::Result<()> {
laravel_rust_devtools::deactivate().await?;
laravel_rust_devtools::activate().await?;
let on = laravel_rust_devtools::is_active().await?;
# let _ = on;
# Ok(())
# }
```

Off, the developer tools are gone for everyone, on the application's machine and with the key
alike: every path under `/_devtools`, the login page too, answers as one that doesn't exist, no page
gets the pill, and nothing is recorded. The history stays, and is there again once they are back
on. The switch is stored under `devtools` in the [feature store](#3-migrate), and each process
reads it:

- when it starts;
- with each request for the developer tools, which every page with the pill sends, so that they
  are gone at once there;
- while it knows them as off, with a page at most every 30 seconds, so that they come back by
  themselves, also after a start while the database was down;
- the process that switches, with its next request, so that a switch in a transaction that rolls
  back changes nothing;
- a queue worker after each job; the scheduler before each task.

A switch the store can't give counts as off, and the process logs a warning once, until it can
read it again.

## What a trace records

Each request, console command, queued job, scheduled task, workflow step and tick becomes a trace:
the spans and log lines inside it, at `DEBUG` and above, of the framework, the application's own
crates and the packages it builds from a path. A trace keeps at most 1 000 spans and 500 log
lines, and counts those it leaves out; a longer value is cut after 4 KiB.

Values are recorded as they were written, with these exceptions:

- A field whose name suggests a secret is recorded as `[masked]`, by the list the Laravel for
  Rust packages share in `laravel-rust-support` (`is_secret_name`): a name that contains
  `passw`, `secret`, `token`, `crypt`, `credential`, `authorization`, `bearer`, `cookie`,
  `certificate`, `signature`, `session`, `sessid`, `api_key`, `apikey` or `private_key`, holds a
  word such as `pin`, `otp` or `jwt`, or ends in `key` or `code`, such as `x-api-key`,
  `session_id` or `recovery_codes`, but not `primary_key` or `zip_code`.
- In every other text, a log line's message and a field with an ordinary name, a secret that shows
  by its shape is masked on its own: the token after `Bearer `, the credentials after
  `Authorization: Basic `, a JSON Web Token, signed or encrypted, a private key in PEM and the
  password of a URL (`postgres://app:[masked]@db/app`), also one holding a raw `/` or `@`, but not
  one holding a raw space, which stays as written; where the URL's path holds an `@` too, more of it
  is masked. So is an API key with a service's prefix, the prefix kept so that you see whose key it
  was: GitHub's and GitLab's tokens (`ghp_[masked]`, `github_pat_…`, `glpat-`), Stripe's secret,
  restricted and webhook keys (`sk_live_`, `rk_prod_`, `whsec_` …), AWS access key IDs (`AKIA`,
  `ASIA`, `ABIA`, `ACCA`), Slack's tokens (`xoxb-`, `xoxp-`, `xoxa-`, `xoxr-`, `xoxs-`, `xoxe-`,
  `xapp-`), Google's API keys (`AIza`), npm's and Hugging Face's tokens (`npm_`, `hf_`) and OpenAI's
  and Anthropic's keys (`sk-proj-`, `sk-svcacct-`, `sk-admin-`, `sk-ant-`), also right after an
  encoded or escaped character such as `%3D` or `\n`. Any other secret there, such as a password in
  a sentence or a key without a shape of its own, is recorded as written.
- A request's path loses each segment that looks like a token, a run of at least 16 letters and
  digits holding both, such as the one in `/reset-password/[masked]`: in the trace's name, its
  `path` and `url.path`, and the line that ends the request; the trace's `route` still names it
  (`/reset-password/{token}`). Words, numbers and UUIDs stay; an ID such as a ULID, whose run is that
  long, is masked too. A token of letters alone or digits alone, or one whose runs stay shorter
  because `-` or `_` split them, stays as written: keep tokens out of paths where you can, in the
  body of a `POST`.
- What the framework's errors say, and every field named `error`, is recorded as `[masked]` until
  `DEVTOOLS_ERROR_TEXT=true`: a trace keeps an error's kind, where it was raised and when.
- What a mail, SMS or broadcast says stays out: a trace keeps which message it was, not its
  recipients, subject, text or payload.
- Libraries whose lines carry values are never recorded: the framework's database drivers
  `tokio_postgres`, `mysql_async`, `mysql_common` and `rusqlite`, and `sqlx` with every crate named
  `sqlx_*` (a query's SQL with its parameters or literals), `lettre` (the SMTP conversation) and
  `aws_smithy_runtime` (an S3 object's key). They are told apart by where Cargo keeps their sources; a build that keeps
  them elsewhere, such as `cargo vendor`, Nix or `--remap-path-prefix`, records the lines of other
  downloaded crates too.

## The pill

The script, `/_devtools/launcher.js`, puts a pill at the bottom of the page: the page's last request
with its method, path, status, duration and number of queries, and what deserves a look (a server
error, log lines at `warn` or above, a query run more than once). It follows each request the page
makes with `fetch` or `XMLHttpRequest`, Inertia's visits among them, and counts those since the
page loaded. Drag it to any edge; the arrow keys on its logo do the same, and the logo collapses it.
`Shift+Alt+D` hides and shows it. In a window narrower than 768 pixels, such as a phone's, it starts
on the right edge, where it covers only what scrolls past, and shows only its logo while it rests; a
tap on the logo opens the panel. In a vertical pill the duration breaks onto a second line. It
speaks German on a German page and English otherwise, and follows the system's light or dark mode.

The pill lives in a shadow root of its own element, which sits between `<head>` and `<body>`: the
page's styles don't reach it, and its styles don't reach the page. To see the requests, it wraps
the page's `fetch` and `XMLHttpRequest`, and reads only the responses of the application's own
origin. The script is built into the crate; an application needs no Node for it.

Under a `Content-Security-Policy` the pill keeps working. Its styles are an adopted style sheet,
which a `style-src` without `'unsafe-inline'` allows. The script tag carries the nonce of the page's
scripts, taken from the policy's header or, for a policy in a `<meta>` tag, from a `<script nonce>`
of the page. A policy that allows neither `'self'` nor a nonce, such as one with hashes only or
with `'strict-dynamic'` and no nonce, keeps the launcher out; the application's log then says so,
once. While someone types in a field of the page, `Shift+Alt+D` stays the page's, and the pill
doesn't print.

A wrapper the page put around `fetch` before the launcher sees the launcher's own requests too:
up to seven per request of the page, to `/_devtools/api/traces/…`, while that request's trace is
being written. A logger or error tracker of the page may report them.


## The panel

The pill's logo opens the panel, docked to the bottom of the window, or filling a window narrower
than 768 pixels. Drag its upper edge, or move it with the arrow keys, to change its height, which
the browser keeps. `Escape`, other than in a field, its close button, the logo and `Shift+Alt+D`
close it.

On the left is the history: every recorded trace of the application's processes, the newest
first, with its kind, status, duration, queries and what deserves a look, to filter by kind, to
search, and to narrow to those with hints. While the panel is open it shows the trace of the page's
newest response, until another one is chosen. Clearing the history asks first. A browser the
developer tools no longer let in is told so, and pointed to the login page if the application has a
key.

A trace has six views:

- **Overview**: what ran and what was logged, by kind and level, the work's own fields, and what
  the trace left out. Time the work spent outside every span, such as hashing a password, is
  pointed out.
- **Timeline**: the spans on one time axis, nested in the span around each, with the log lines as
  marks. A span shows its kind, target, start, duration, fields and the lines written in it.
- **SQL**: the queries in the order they ran or grouped by statement. It marks a statement that ran
  more than once, slow queries (100 ms or more), failed ones, and transactions with where they
  began, committed or rolled back. The same `SELECT` three times or more inside the same span, or in
  calls of the same function (a `#[tracing::instrument]` function called for each row), is pointed
  out as a likely N+1. The same query from functions of different names is only marked as run more
  than once.
- **Logs**: the lines, filtered by level and text.
- **More**: outgoing HTTP, cache, Redis, mail, SMS and nested work, by kind.
- **Errors**: the failed work (a response with a server error counts too), its failed spans and
  the lines written at `error`.

From every view, a button opens a span in the timeline.

![A request's timeline, in the dark appearance](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-devtools/main/docs/images/timeline-en-dark.png)

**Copy for AI** puts the trace on the clipboard as Markdown, for a question to an AI: what it was
and how it ended, its timeline, its queries by statement with what stands out, what failed, the
lines at `warn` or above, and the work's fields. It keeps the first 60 spans and the first 30
statements, failed spans and lines, counts the rest, and stops at 100,000 characters, saying so. It
holds what the panel shows, masked as it was
recorded, and no more: a value in a message or in a field with an ordinary name is copied as
written, so read it before you send it anywhere. Over plain HTTP, other than on `localhost`, the
browser gives the panel no clipboard; it says so. **Export as JSON** saves the trace as the
developer tools' API gave it.

The panel is a page of its own, `/_devtools`, in a frame: the application's styles don't reach it,
and it runs under its own `Content-Security-Policy`, with its own script and styles only, framed by
the application's own pages only. It speaks German or English and has a light, dark and system
appearance. Its script and styles are built into the crate; the licenses of the packages they hold
are in `dist/THIRD-PARTY-LICENSES.txt`.


## The routes

All under `/_devtools`, for whoever may see the developer tools while they are
[switched on](#switching-them-off); to everyone else, and to everyone while they are off, they don't
exist.

| Method | Path | What it does |
| --- | --- | --- |
| `GET` | `/_devtools` | The panel, a page of its own in a frame |
| `GET` | `/_devtools/launcher.js` | The pill's script, added to the application's pages |
| `GET` | `/_devtools/panel.js`, `/_devtools/panel.css` | The panel's script and styles |
| `GET` | `/_devtools/api/traces` | The history as JSON, the newest first; `kind` and `limit` narrow it |
| `GET` | `/_devtools/api/traces/{id}` | One trace as JSON |
| `GET` | `/_devtools/api/traces/{id}/summary` | What the pill shows of one trace |
| `DELETE` | `/_devtools/api/traces` | Clears the history; `204` |
| `GET`, `POST` | `/_devtools/login` | The page for the key, only with `DEVTOOLS_KEY` set |
| `POST` | `/_devtools/logout` | Forgets the key's cookie |

## Without Inertia

The developer tools don't need Inertia, React or any frontend of the application. The pill comes
into every HTML page of the `web` routes, however the application renders it, and the panel is a
page of its own. An application that builds its own view of the history reads it as JSON from
`/_devtools/api/traces`.

## Configuration

| Variable | Default | What it does |
| --- | --- | --- |
| `DEVTOOLS_ENABLED` | unset | `false` turns the developer tools off. `true` asks for them: a build with debug assertions that runs with any `APP_ENV` other than `local`, except in its tests, then refuses to start. A build without them has nothing to start: it ignores the setting and logs a warning. Any value but a yes or a no stops the application. |
| `DEVTOOLS_ERROR_TEXT` | `false` | Records what errors say, which may quote a value. Everyone who can read the traces sees those texts, as the developer tools' API at `/_devtools/api` gives them. |
| `DEVTOOLS_KEY` | unset | The key that lets in a browser on another machine, 32 to 72 bytes; `openssl rand -hex 24` makes one. A build with debug assertions doesn't start with a shorter or longer one. Unset, there is no login page. A build without debug assertions ignores the key and logs a warning that it is set: it belongs in no environment such a build runs in. |
| `DEVTOOLS_LOCAL` | `true` | `false` stops letting in a browser on the application's own machine without the key. |

## Limitations

A server stopped with Ctrl+C loses the traces of requests that weren't written yet. A console
command or a job in a process that ends right after it may, rarely, lose its trace: the trace is
handed over when the work's span closes, which a database library can delay until after the work
has returned.

A proxy or tunnel on the application's own machine can't be told from a local browser: see
"A browser on the application's own machine" above for `DEVTOOLS_LOCAL=false` or a trusted proxy.

Planned for later versions: an inspector for the application itself (routes, pages, schema,
migrations, queues, feature flags, translations), Inertia props, and `EXPLAIN` for a query.

## Developing

The repository is a workspace: the crate in `crates/laravel-rust-devtools`, and in `frontend/` the
pill's TypeScript and the panel's React, built with Vite into the crate's `dist/`, which is checked
in. `docs/images` holds this README's screenshots, taken by `frontend/tests/panel-screens.spec.ts`.

```shell
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
cargo package -p laravel-rust-devtools --locked
scripts/rust-like-ci.sh   # CI's Rust jobs with the Rust CI pins, in Docker
```

Tests use an in-memory SQLite database and need no `.env` file or database server: the public API's
in `crates/laravel-rust-devtools/tests/devtools`, the inner workings' in `src/tests`.

```shell
cd frontend
npm ci
npm run check   # types, formatting (oxfmt) and lints (oxlint); `npm run fmt` formats
npm run build   # the same bytes for the same lockfile
npx playwright test
```

## Starter kit

[laravel-rust-react-starter-kit](https://github.com/bastianhenneberg/laravel-rust-react-starter-kit) is a Laravel for Rust application with React and Inertia that has this package built in: the pill and the panel in development, with requests, console commands, queued jobs and scheduled tasks. Start a new app from it (Use this template on GitHub) to see the package at work, or to begin with it already set up.

## License

MIT, see [LICENSE](https://github.com/bastianhenneberg/laravel-rust-devtools/blob/main/LICENSE).
