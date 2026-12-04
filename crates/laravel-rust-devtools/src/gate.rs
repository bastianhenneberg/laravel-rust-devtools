//! The condition an application may put on who sees the developer tools.

#[cfg(debug_assertions)]
use std::pin::Pin;
#[cfg(debug_assertions)]
use std::sync::Arc;

use laravel::http::Request;

/// Who may see the developer tools, beyond what [`DevtoolsServiceProvider`] already checks, or
/// instead of it.
///
/// The provider asks the gate in the `web` middleware group, after the session has started: a gate
/// may ask who is logged in. A gate that says no, or fails, hides the toolbar and answers the
/// developer tools' own pages with `404`. How the provider sets it decides whom it asks:
///
/// - Set with [`with_gate`], it narrows: it is asked only for those the provider lets in, on the
///   application's machine or with the key. The CSRF check may answer before it with `419`, and the
///   router, for a method a route doesn't have, with `405`, or `200` for `OPTIONS`, and `Allow`: it
///   hides what the developer tools hold, not that they are there.
/// - Set with [`with_admitting_gate`], it also lets in on its own: it is asked for everyone else,
///   such as a browser behind a proxy without the key. Whom it turns away gets what the application
///   answers a path that doesn't exist, as long as its fallback answers with `404` as
///   `laravel::abort(404)` does.
///
/// ```
/// use laravel::http::Request;
/// use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};
///
/// /// Only those logged in.
/// struct LoggedIn;
///
/// impl DevtoolsGate for LoggedIn {
///     async fn allows(&self, request: &Request) -> laravel::Result<bool> {
///         request.authenticated().await
///     }
/// }
///
/// laravel::Application::configure().with_providers(|providers| {
///     providers.add(DevtoolsServiceProvider::new().with_gate(LoggedIn));
/// });
/// ```
///
/// [`DevtoolsServiceProvider`]: crate::DevtoolsServiceProvider
/// [`with_gate`]: crate::DevtoolsServiceProvider::with_gate
/// [`with_admitting_gate`]: crate::DevtoolsServiceProvider::with_admitting_gate
pub trait DevtoolsGate: Send + Sync + 'static {
    /// Whether the request may see the developer tools.
    ///
    /// # Errors
    ///
    /// An error, such as a database that can't be reached, counts as no.
    fn allows(&self, request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send;
}

/// A [`DevtoolsGate`] behind a pointer, whatever its type.
#[cfg(debug_assertions)]
pub(crate) trait AnyGate: Send + Sync {
    fn allows<'a>(&'a self, request: &'a Request) -> Pin<Box<dyn Future<Output = laravel::Result<bool>> + Send + 'a>>;
}

#[cfg(debug_assertions)]
impl<G: DevtoolsGate> AnyGate for G {
    fn allows<'a>(&'a self, request: &'a Request) -> Pin<Box<dyn Future<Output = laravel::Result<bool>> + Send + 'a>> {
        Box::pin(DevtoolsGate::allows(self, request))
    }
}

/// The gate as the application set it, with whom the provider asks it.
#[cfg(debug_assertions)]
#[derive(Clone)]
pub(crate) enum Gate {
    /// Asked for whom the rules let in, and may turn them away.
    Narrowing(Arc<dyn AnyGate>),
    /// Asked for whom the rules keep out, and may let them in.
    Admitting(Arc<dyn AnyGate>),
}
