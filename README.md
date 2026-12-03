# Laravel for Rust DevTools

Developer tools for [Laravel for Rust](https://laravel.com/rust) applications.

> **Under construction.** Nothing is published yet. What exists so far records requests, jobs
> and commands, and shows each page's last request in a pill; the panel that shows the rest comes
> next.
>
> Deutsch: [README.de.md](README.de.md)

Planned: a floating toolbar for applications in development, with an inspector for the application
(routes, pages, schema, migrations, queues, feature flags, translations) and a debugger for each
request (timeline, queries, cache, outgoing HTTP, logs, Inertia props). It is meant to run only in
development: release builds are to contain none of it.

## Installing

Nothing is published yet: add the crate from a checkout, as a path dependency, and register its
service provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_rust_devtools::DevtoolsServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(DevtoolsServiceProvider::new());
    })
```

The developer tools run only in a build with debug assertions, such as `cargo run` and
`cargo build` by default, with `APP_ENV=local`, and unless `DEVTOOLS_ENABLED=false`. There they
record each request, console command, queued job and scheduled task into `storage/devtools`, which
every process of the application shares. Add it to the application's `.gitignore`:

```gitignore
/storage/devtools
```

Everywhere else the provider adds nothing: not in the application's tests, and not in a build
without debug assertions, such as `cargo build --release` by default, which contains none of the
developer tools: no recording, no routes, no toolbar, no script. Only `DevtoolsConfig` stays, with
the names of its settings, so that an application that sets them in `src/app.rs` builds either way.
What decides is `debug-assertions`, not the profile's name: a profile that turns
them on, release or not, compiles the developer tools in, and then only `APP_ENV=local` keeps them
off.

### Who sees them

Whoever may see the developer tools gets, on each response of the `web` routes, an
`x-devtools-trace` header with the trace's ID and a `Server-Timing` header with its queries and
duration; an HTML page also gets the toolbar's script before `</body>`. Downloads, streamed
responses, partial responses, compressed pages and pages over 5 MB stay as they are. Everyone else gets none of it,
and to them the developer tools' own routes under `/_devtools` don't exist: before routing, the
session and the CSRF check, the developer tools decide by the rules below whether a request reaches
them, and any other request goes on as it came. The application answers it as it answers every
path no route takes, with its own fallback, cookies, CSRF check and `Allow` header. The routes
really live under `/_devtools-routes`, and a request for that path is sent on as unknown too: what
keeps strangers out is this decision, not a secret path.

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
  Wherever such a proxy runs, set `DEVTOOLS_LOCAL=false`, so that only the key lets anyone in. Or
  trust the proxy, `trust_proxies(["127.0.0.1"])`, and have it send `X-Forwarded-For` (in nginx,
  `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`): that header then stays and
  shuts its requests out.
- **Anyone else enters the key**, `DEVTOOLS_KEY`, once at `/_devtools/login`. The key never goes
  in a URL, and the cookie the browser keeps doesn't hold it: it holds when it was issued and an
  HMAC-SHA256 of that time and the key under `APP_KEY`, encrypted as well. It lets in for 12
  hours, which the application checks itself, is `HttpOnly`, sent only to the same site and, over
  HTTPS, only over HTTPS; a new key, or a new `APP_KEY`, logs everyone out. The page takes five
  wrong keys a minute from one address, the one the connection comes from: behind a proxy, every
  client has the proxy's address, so wrong keys from anyone behind it hold everyone behind it off
  for that minute. It answers in German or English, whichever the browser lists first.
- **A gate**, if the application sets one, has the last word, for example to let in only its
  administrators. It sees the request after the session has started, so it may ask who is logged
  in; a gate that fails counts as no. Whom it turns away gets an answer without anything the
  developer tools hold: `404`, the CSRF check's `419` before it, or, for a method a route doesn't
  have, `405` and for `OPTIONS` `200`, each with `Allow`. The gate keeps their contents from someone the
  rules let in, on this machine or with the key, not the fact that they are there:

```rust
use laravel::http::Request;
use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};

struct Administrators;

impl DevtoolsGate for Administrators {
    async fn allows(&self, request: &Request) -> laravel::Result<bool> {
        let user: Option<User> = request.user().await?;
        Ok(user.is_some_and(|user| user.is_admin))
    }
}

providers.add(DevtoolsServiceProvider::new().with_gate(Administrators));
```

| Variable | Default | What it does |
| --- | --- | --- |
| `DEVTOOLS_ENABLED` | unset | `false` turns the developer tools off. `true` asks for them: a build with debug assertions that runs with any `APP_ENV` other than `local`, except in its tests, then refuses to start. A build without them has nothing to start, and ignores it. |
| `DEVTOOLS_ERROR_TEXT` | `false` | Records what errors say, which may quote a value. Everyone who can read the traces sees those texts, as the developer tools' API at `/_devtools/api` gives them. |
| `DEVTOOLS_KEY` | unset | The key that lets in a browser on another machine, 32 to 72 bytes; `openssl rand -hex 24` makes one. A build with debug assertions doesn't start with a shorter or longer one. Unset, there is no login page. |
| `DEVTOOLS_LOCAL` | `true` | `false` stops letting in a browser on the application's own machine without the key. |

A server stopped with Ctrl+C loses the traces of requests that weren't written yet. A console
command or a job in a process that ends right after it may, rarely, lose its trace: the trace is
handed over when the work's span closes, which a database library can delay until after the work
has returned.

### The pill

The script, `/_devtools/launcher.js`, puts a pill at the bottom of the page: the page's last request
with its method, path, status, duration and number of queries, and what deserves a look (a server
error, log lines at `warn` or above, a query run more than once). It follows each request the page
makes with `fetch` or `XMLHttpRequest`, Inertia's visits among them, and counts those since the
page loaded. Drag it to any edge; the arrow keys on its logo do the same, and the logo collapses
it. `Shift+Alt+D` hides and shows it. It speaks German on a German page and English otherwise, and
follows the system's light or dark mode.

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

## Repository layout

| Path | What it is |
| --- | --- |
| `crates/laravel-rust-devtools` | The crate applications install. Its tests run against a minimal application in `tests/common`. |
| `frontend` | The pill's TypeScript, built with Vite into the crate's `dist`, and its Playwright tests. |

## Developing

```shell
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
cargo package -p laravel-rust-devtools --locked
```

The pill's script is built from `frontend/` into `crates/laravel-rust-devtools/dist`, which is
checked in. Its browser tests serve their own pages and need no server:

```shell
cd frontend
npm ci
npm run build   # the same bytes for the same lockfile
npx playwright test
```

Tests use an in-memory SQLite database and need no `.env` file or database server.

## License

MIT, see [LICENSE](LICENSE).
