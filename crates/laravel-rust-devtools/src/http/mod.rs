//! What the developer tools add to an application's HTTP side: the toolbar on its pages, and the
//! routes under `/_devtools` that the toolbar reads.

mod access;
mod api;
mod login;
mod toolbar;

use std::sync::Arc;

use laravel::container::Registrar;
use laravel::http::{Middleware, Next, Request, Response, StatusCode, header};

pub(crate) use access::Access;

use crate::store::Store;

/// Where the developer tools' routes start.
pub(crate) const PREFIX: &str = "/_devtools";

/// Add the toolbar, its API over `store` and its login page to the application, for the
/// collector with the key `collector`.
pub(crate) fn register(app: &mut Registrar, store: Arc<dyn Store>, collector: u64, access: Access) {
    app.instance(api::History(store));
    app.instance(access.clone());
    app.middleware().append(Hidden);
    app.middleware().web(|web| {
        web.append(toolbar::Toolbar {
            access: access.clone(),
            collector,
        });
    });
    let login = access.key.is_some();
    app.routing().web(move |route| {
        route.prefix(PREFIX).group(|route| {
            // Without a key there is no login page: its path is as unknown as any other.
            if login {
                route.get("/login", login::show);
                route.post("/login", login::store);
            }
            route.middleware(Guard(access)).group(|route| {
                route.post("/logout", login::destroy);
                route.get("/api/traces", api::index);
                route.delete("/api/traces", api::clear);
                route.get("/api/traces/{id}", api::show);
            });
        });
    });
}

/// Answers under `/_devtools` exactly as for a path that doesn't exist, wherever a response could
/// tell that one does: a `404` from inside the `web` group, which comes with its session's cookies, a
/// `405`, or the `Allow` header of an `OPTIONS` request. It runs outside every group, where the
/// router's own `404` is made.
struct Hidden;

impl Middleware for Hidden {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let ours = request
            .path()
            .strip_prefix(PREFIX)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
        let response = next.run(request).await;
        if ours && (response.status() == StatusCode::NOT_FOUND || response.headers().contains_key(header::ALLOW)) {
            laravel::abort!(404);
        }

        Ok(response)
    }
}

/// Answers `404` to whoever may not see the developer tools, as if they weren't there.
struct Guard(Access);

impl Middleware for Guard {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if !self.0.allows(&request).await {
            laravel::abort!(404);
        }

        Ok(next.run(request).await)
    }
}
