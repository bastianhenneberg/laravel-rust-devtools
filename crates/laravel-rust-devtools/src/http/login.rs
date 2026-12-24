//! `/_devtools/login`: the page where someone who isn't on the application's machine enters the
//! key, which a cookie then carries.

use std::net::{IpAddr, Ipv6Addr};

use axum::http::HeaderValue;
use laravel::container::Inject;
use laravel::cookie::{Cookie, SameSite};
use laravel::hash::Password;
use laravel::http::{Redirect, Request, Response, StatusCode, header};
use laravel::rate_limit::{self, Limit};
use laravel::time::ToSpan;
use laravel::validation::ValidRequest;

use super::access::{self, Access, COOKIE, COOKIE_HOURS, DEVICE_COOKIE, DEVICE_DAYS, Proof};

/// How many wrong keys a client may enter a minute.
const ATTEMPTS: u32 = 5;

/// What the login form sends.
#[laravel::input]
#[validate(anyone)]
pub(crate) struct Login {
    #[validate(required)]
    key: Password,
}

/// `GET /_devtools/login`: the form. The route exists only when the application has a key.
pub(crate) async fn show(request: Request) -> laravel::Result<Response> {
    page(&request, StatusCode::OK, None)
}

/// `POST /_devtools/login`: a cookie that lets in, if it is the key, and one that remembers the
/// browser. Wrong keys are limited for a remembered browser on its own, and for everyone else for
/// each address a connection comes from, an IPv6 address by its /64, whatever client a proxy names.
pub(crate) async fn store(access: Inject<Access>, login: ValidRequest<Login>) -> laravel::Result<Response> {
    let request = login.request();
    let attempts = access.remembered_device(request).map_or_else(
        || {
            let network = access::peer(request).map_or_else(String::new, |peer| network(peer).to_string());
            format!("devtools-login:{network}")
        },
        |device| format!("devtools-login:device:{device}"),
    );
    let limit = Limit::per_minute(ATTEMPTS);

    if rate_limit::check(&attempts, limit).await?.is_err() {
        return page(request, StatusCode::TOO_MANY_REQUESTS, Some(Notice::TooMany));
    }
    if !access.is_key(login.key.as_str()) {
        rate_limit::hit(&attempts, limit).await?;
        return page(request, StatusCode::UNPROCESSABLE_ENTITY, Some(Notice::Wrong));
    }
    rate_limit::clear(&attempts).await?;

    let app_key = request.encrypter()?.key();
    let key = Cookie::new(COOKIE, access.cookie(Proof::Key, app_key)?)
        .path("/")
        .same_site(SameSite::Strict)
        .secure(request.is_secure())
        .max_age(COOKIE_HOURS.hours());
    let device = Cookie::new(DEVICE_COOKIE, access.cookie(Proof::Device, app_key)?)
        .path(format!("{}/login", super::PREFIX))
        .same_site(SameSite::Strict)
        .secure(request.is_secure())
        .max_age(DEVICE_DAYS.days());

    Ok(Response::new(Redirect::to("/").with_cookie(key).with_cookie(device)))
}

/// Whom the limit counts at `peer`: an IPv4 address itself, an IPv6 address with all others of its /64, the block one
/// connection usually gets.
///
/// `request.ip_network()` cuts the same way, but takes the client a trusted proxy names, and with
/// `TRUSTED_PROXIES=*` anyone names a new one for each guess. laravel-rust 0.5 has the cut for an address of one's
/// own only inside the framework; once `ip_network` is public there, it replaces this.
fn network(peer: IpAddr) -> IpAddr {
    match peer {
        IpAddr::V4(_) => peer,
        IpAddr::V6(address) => Ipv6Addr::from_bits(address.to_bits() & (u128::MAX << 64)).into(),
    }
}

/// `POST /_devtools/logout`: the cookie, gone.
pub(crate) async fn destroy() -> Redirect {
    Redirect::to("/").without_cookie(Cookie::new(COOKIE, "").path("/"))
}

/// Why the form is shown again.
#[derive(Clone, Copy)]
enum Notice {
    Wrong,
    TooMany,
}

/// The page's texts, in German or English.
struct Texts {
    lang: &'static str,
    title: &'static str,
    label: &'static str,
    submit: &'static str,
    wrong: &'static str,
    too_many: &'static str,
}

const ENGLISH: Texts = Texts {
    lang: "en",
    title: "Developer tools",
    label: "Key",
    submit: "Open",
    wrong: "That isn't the key.",
    too_many: "Too many wrong keys. Try again in a minute.",
};

const GERMAN: Texts = Texts {
    lang: "de",
    title: "Entwicklerwerkzeuge",
    label: "Schlüssel",
    submit: "Öffnen",
    wrong: "Das ist nicht der Schlüssel.",
    too_many: "Zu viele falsche Schlüssel. Versuch es in einer Minute noch einmal.",
};

/// The texts in the language the browser lists first, of the two; quality values aren't weighed.
fn texts(request: &Request) -> &'static Texts {
    let german = request
        .header("accept-language")
        .and_then(|languages| languages.split(',').next())
        .is_some_and(|first| first.trim().to_ascii_lowercase().starts_with("de"));
    if german { &GERMAN } else { &ENGLISH }
}

/// The form. Its texts are the crate's own; the one value from elsewhere, the session's CSRF token,
/// comes escaped in the framework's `csrf_field`.
fn page(request: &Request, status: StatusCode, notice: Option<Notice>) -> laravel::Result<Response> {
    let texts = texts(request);
    let csrf_field = laravel::session::csrf_field()?;
    let notice = match notice {
        None => String::new(),
        Some(Notice::Wrong) => format!("<p role=\"alert\">{}</p>", texts.wrong),
        Some(Notice::TooMany) => format!("<p role=\"alert\">{}</p>", texts.too_many),
    };
    let html = format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light dark\">\n\
         <meta name=\"robots\" content=\"noindex\">\n<title>{title}</title>\n</head>\n<body>\n\
         <main>\n<h1>{title}</h1>\n{notice}\n<form method=\"POST\" action=\"{prefix}/login\">\n\
         {csrf_field}\n\
         <label for=\"key\">{label}</label>\n\
         <input id=\"key\" name=\"key\" type=\"password\" autocomplete=\"current-password\" required autofocus>\n\
         <button type=\"submit\">{submit}</button>\n</form>\n</main>\n</body>\n</html>\n",
        lang = texts.lang,
        title = texts.title,
        label = texts.label,
        submit = texts.submit,
        prefix = super::PREFIX,
    );

    // The page holds the session's CSRF token.
    let mut response = Response::new(laravel::view::Html::raw(html)).with_status(status);
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ipv6_address_counts_with_its_network_and_an_ipv4_address_alone() {
        let of = |address: &str| network(address.parse().expect("an address")).to_string();

        assert_eq!(of("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2::");
        assert_eq!(of("2001:db8:1:2:ffff::1"), "2001:db8:1:2::");
        assert_ne!(of("2001:db8:1:3::1"), of("2001:db8:1:2::1"));
        assert_eq!(of("203.0.113.7"), "203.0.113.7");
    }
}
