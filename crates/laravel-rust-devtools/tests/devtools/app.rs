//! The application the HTTP tests send their requests to: local, with the developer tools, a page
//! and a way to sign in. The crate's own HTTP tests in `src/tests` use this file too.
// Test code: `clippy.toml`'s `allow-expect-in-tests` reaches a helper only inside `cfg(test)`.
#![cfg(test)]

use std::path::Path;

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};

/// A key of the length the developer tools accept.
pub(crate) const KEY: &str = "a-key-of-thirty-two-or-more-characters";

/// One application key for every test, so a cookie one application encrypted, another reads.
pub(crate) const APP_KEY: &str = "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

/// A browser on another machine.
pub(crate) const STRANGER: [u8; 4] = [203, 0, 113, 7];

/// A proxy in a Docker network, such as the one in front of a development stack.
pub(crate) const PROXY: [u8; 4] = [172, 18, 0, 2];

/// The files `frontend/` builds, as `dist/` holds them, with their content type.
pub(crate) const BUILT: [(&str, &str, &str); 3] = [
    (
        "/_devtools/launcher.js",
        "launcher.js",
        "text/javascript; charset=utf-8",
    ),
    ("/_devtools/panel.js", "panel.js", "text/javascript; charset=utf-8"),
    ("/_devtools/panel.css", "panel.css", "text/css; charset=utf-8"),
];

/// A local application with the developer tools, as `provider` sets them up.
pub(crate) fn create(root: &Path, envs: &[(&str, &str)], provider: DevtoolsServiceProvider) -> Application {
    create_with(root, envs, provider, |_| {})
}

/// The same, with the `web` routes `more` adds.
pub(crate) fn create_with(
    root: &Path,
    envs: &[(&str, &str)],
    provider: DevtoolsServiceProvider,
    more: fn(&mut Router),
) -> Application {
    configure_with(root, more)
        .with_envs(envs.iter().copied())
        .with_providers(move |providers| {
            providers.add(provider.clone());
        })
        .create()
}

/// A local application with a page, a way to sign in and the `web` routes `more` adds, still
/// without the developer tools.
pub(crate) fn configure_with(root: &Path, more: fn(&mut Router)) -> ApplicationBuilder {
    crate::harness::configure()
        .with_envs([
            ("APP_BASE_PATH", root.to_string_lossy().as_ref()),
            ("APP_ENV", "local"),
            ("APP_URL", "http://localhost:8000"),
            ("APP_KEY", APP_KEY),
        ])
        .with_routing(move |routing, _| {
            routing.web(move |route| {
                route.get("/page", async || -> laravel::Result<laravel::view::Html> {
                    laravel::db::query!("SELECT 1").statement().await?;
                    Ok(laravel::view::Html::raw("<html><body><h1>Orders</h1></body></html>"))
                });
                route.get("/sign-in", async |request: Request| -> laravel::Result<&'static str> {
                    request.session()?.put("developer", true);
                    Ok("signed in")
                });
                more(route);
            });
        })
}

/// A local application with the developer tools as they come.
pub(crate) fn local(root: &Path) -> Application {
    create(root, &[], DevtoolsServiceProvider::new())
}

/// Lets no one in.
pub(crate) struct No;

impl DevtoolsGate for No {
    fn allows(&self, _request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(false))
    }
}

/// Whoever signed in at `/sign-in`, as the session tells.
pub(crate) struct Developer;

impl DevtoolsGate for Developer {
    fn allows(&self, request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(request.session().map(|session| session.has("developer")))
    }
}
