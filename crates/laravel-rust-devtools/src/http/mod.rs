//! What the developer tools add to an application's HTTP side: the toolbar on its pages, and the
//! routes under `/_devtools` that the toolbar reads.

mod access;
mod api;
mod login;
mod toolbar;

use std::sync::Arc;

use laravel::container::Registrar;
use laravel::http::{Middleware, Next, Request, Response};

pub(crate) use access::Access;

use crate::store::Store;

/// Where the developer tools' routes start.
pub(crate) const PREFIX: &str = "/_devtools";

/// Add the toolbar, its API over `store` and its login page to the application, for the
/// collector with the key `collector`.
pub(crate) fn register(app: &mut Registrar, store: Arc<dyn Store>, collector: u64, access: Access) {
    app.instance(api::History(store));
    app.instance(access.clone());
    app.middleware().web(|web| {
        web.append(toolbar::Toolbar {
            access: access.clone(),
            collector,
        });
    });
    app.routing().web(|route| {
        route.prefix(PREFIX).group(|route| {
            route.get("/login", login::show);
            route.post("/login", login::store);
            route.post("/logout", login::destroy);
            route.middleware(Guard(access)).group(|route| {
                route.get("/api/traces", api::index);
                route.delete("/api/traces", api::clear);
                route.get("/api/traces/{id}", api::show);
            });
        });
    });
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
