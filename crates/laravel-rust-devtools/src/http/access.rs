//! Who may see the developer tools: someone on the application's own machine, or with the key,
//! and in either case whom the application's gate lets in.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::extract::ConnectInfo;
use laravel::http::Request;
use subtle::ConstantTimeEq;

use crate::gate::AnyGate;

/// The cookie that carries the key and when it was issued, encrypted by the `web` group's
/// `EncryptCookies`.
pub(crate) const COOKIE: &str = "devtools_key";

/// How long the cookie lets someone in. The application checks it, not only the browser.
pub(crate) const COOKIE_HOURS: i64 = 12;

/// Headers a proxy adds that the framework's trusted-proxy check leaves in place. The headers it
/// removes from a proxy it doesn't trust, such as `X-Forwarded-For`, are gone before any middleware
/// runs, so they can't tell a proxied request from a local one: these sometimes can.
const PROXY_HEADERS: [&str; 13] = [
    "forwarded",
    "x-forwarded-for",
    "x-forwarded-host",
    "x-forwarded-port",
    "x-forwarded-prefix",
    "x-forwarded-proto",
    "x-forwarded-server",
    "x-real-ip",
    "via",
    "cf-connecting-ip",
    "true-client-ip",
    "x-client-ip",
    "fastly-client-ip",
];

/// The rules, as the application's configuration sets them.
#[derive(Clone)]
pub(crate) struct Access {
    pub(crate) key: Option<Arc<str>>,
    local: bool,
    gate: Option<Arc<dyn AnyGate>>,
}

impl Access {
    pub(crate) fn new(key: Option<&str>, local: bool, gate: Option<Arc<dyn AnyGate>>) -> Self {
        Self {
            key: key.map(Arc::from),
            local,
            gate,
        }
    }

    /// Whether `request` may see the developer tools. A gate that fails says no.
    pub(crate) async fn allows(&self, request: &Request) -> bool {
        let admitted = (self.local && on_this_machine(request))
            || request.cookie(COOKIE).is_some_and(|cookie| self.admits(&cookie));
        if !admitted {
            return false;
        }

        match &self.gate {
            None => true,
            Some(gate) => gate.allows(request).await.unwrap_or_else(|error| {
                tracing::warn!(%error, "the developer tools' gate failed, so it counts as no");
                false
            }),
        }
    }

    /// The cookie's content for someone who entered the key: when it was issued, and the key, so
    /// that a new key shuts out every cookie made with the old one.
    pub(crate) fn cookie(&self) -> String {
        let issued = laravel::now().timestamp().as_second();
        format!("{issued}.{}", self.key.as_deref().unwrap_or_default())
    }

    /// Whether the cookie's content holds the current key and was issued less than
    /// [`COOKIE_HOURS`] ago, whatever the browser does with its `Max-Age`.
    fn admits(&self, cookie: &str) -> bool {
        let Some((issued, key)) = cookie.split_once('.') else {
            return false;
        };
        let now = laravel::now().timestamp().as_second();
        let fresh = issued
            .parse::<i64>()
            .is_ok_and(|issued| issued <= now && now - issued < COOKIE_HOURS * 60 * 60);
        fresh && self.is_key(key)
    }

    /// Whether `given` is the key, compared in constant time. Without a key, nothing is.
    pub(crate) fn is_key(&self, given: &str) -> bool {
        self.key
            .as_deref()
            .is_some_and(|key| bool::from(key.as_bytes().ct_eq(given.as_bytes())))
    }
}

/// Whether the request comes from the machine the application runs on, with nothing between: a
/// loopback peer, for a loopback host name, with no sign of a proxy.
fn on_this_machine(request: &Request) -> bool {
    let peer = request
        .extension::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip().to_canonical());
    // A trusted proxy's client comes with the proxy's `X-Forwarded-For`, which counts as a proxy.
    peer.is_some_and(|peer| peer.is_loopback())
        && loopback_host(&request.host())
        && PROXY_HEADERS.iter().all(|name| request.header(*name).is_none())
}

/// Whether `host` names the machine itself: `localhost`, a name under it, or a loopback address.
fn loopback_host(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host.to_ascii_lowercase().ends_with(".localhost")
        || host.parse::<IpAddr>().is_ok_and(|address| address.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_machine_s_own_names_are_loopback_hosts() {
        for host in [
            "localhost",
            "LOCALHOST",
            "app.localhost",
            "127.0.0.1",
            "127.8.0.1",
            "::1",
            "[::1]",
        ] {
            assert!(loopback_host(host), "{host}");
        }
        for host in [
            "example.com",
            "localhost.example.com",
            "10.0.0.1",
            "0.0.0.0",
            "",
            "evil-localhost",
        ] {
            assert!(!loopback_host(host), "{host}");
        }
    }

    #[test]
    fn only_the_key_itself_is_the_key() {
        let access = Access::new(Some("k".repeat(32).as_str()), true, None);

        assert!(access.is_key(&"k".repeat(32)));
        assert!(!access.is_key(&"k".repeat(31)));
        assert!(!access.is_key(&"k".repeat(33)));
        assert!(!access.is_key(""));
        assert!(!Access::new(None, true, None).is_key(""));
    }
}
