//! Secrets that a text gives away by their shape, whatever the field holding it is called: a
//! bearer token, the credentials of an `Authorization: Basic` header, a JSON Web Token (signed or
//! encrypted), a private key in PEM, the password of a URL, and an API key of a service that marks
//! its keys with a prefix. A field whose name suggests a secret is masked whole before this; here
//! the rest of a text stays readable. A request's path loses the segments that look like a token.

use std::borrow::Cow;
use std::ops::Range;

use crate::collector::MASKED;

/// `text` with every secret it shows by its shape replaced by `[masked]`.
pub(crate) fn scrub(text: &mut String) {
    for find in [
        private_keys,
        bearer_tokens,
        basic_credentials,
        json_web_tokens,
        url_passwords,
        prefixed_keys,
    ] {
        for range in joined(find(text)).into_iter().rev() {
            text.replace_range(range, MASKED);
        }
    }
}

/// `ranges` in order, with those that overlap joined into one, so that each mask replaces text
/// no other one has replaced: a secret may hold another, such as the password of a URL that
/// holds a URL with a password of its own, and both go under the one mask.
fn joined(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_unstable_by_key(|range| range.start);
    let mut joined: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match joined.last_mut() {
            Some(last) if range.start < last.end => last.end = last.end.max(range.end),
            _ => joined.push(range),
        }
    }
    joined
}

/// A PEM block of a private key, from its `BEGIN` line to its `END` line, or to the end of a text
/// cut off before it.
fn private_keys(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(begin) = text[from..].find("-----BEGIN ").map(|at| from + at) {
        let label_start = begin + "-----BEGIN ".len();
        let Some(label_len) = text[label_start..].find("-----") else {
            break;
        };
        let label = &text[label_start..label_start + label_len];
        let after_header = label_start + label_len + "-----".len();
        if !label.contains("PRIVATE KEY") {
            from = after_header;
            continue;
        }
        let footer = format!("-----END {label}-----");
        let end = text[after_header..]
            .find(&footer)
            .map_or(text.len(), |at| after_header + at + footer.len());
        found.push(begin..end);
        from = end;
    }
    found
}

/// The token after `Bearer ` in any case, as an `Authorization` header shows it.
fn bearer_tokens(text: &str) -> Vec<Range<usize>> {
    after_scheme(text, "bearer ", |_, token| token.len() >= 8)
}

/// The base64 `user:password` after `Authorization: Basic `, in any case, also as a map shows the
/// header (`"authorization": "Basic …"`): after the header's name only, as `basic` alone is an
/// ordinary word.
fn basic_credentials(text: &str) -> Vec<Range<usize>> {
    after_scheme(text, "basic ", |before, token| {
        !token.is_empty()
            && before
                .trim_end_matches([' ', '"', '\'', ':', '='])
                .ends_with("authorization")
    })
}

/// The token after each `scheme`, which ends in a space, in any case, and past more spaces, that
/// `keep` keeps: it is given what comes before the scheme, in lower case, and the token. A token
/// masked already is kept out.
fn after_scheme(text: &str, scheme: &str, keep: impl Fn(&str, &str) -> bool) -> Vec<Range<usize>> {
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find(scheme).map(|at| from + at) {
        let mut start = after_spaces(text, at + scheme.len());
        // A scheme written twice, as in `Bearer Bearer <token>`, is no token: what follows it is.
        while lower[start..].starts_with(scheme) {
            start = after_spaces(text, start + scheme.len());
        }
        let end = start + token_len(&text[start..]);
        let token = &text[start..end];
        if token != MASKED && keep(&lower[..at], token) {
            found.push(start..end);
        }
        from = end.max(start);
    }
    found
}

/// Base64url parts joined by dots, the first a JSON object (`eyJ`): three for a signed JSON Web
/// Token (JWS), five for an encrypted one (JWE), whose encrypted key part may be empty. A dot
/// right after it ends a sentence, not the token.
fn json_web_tokens(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = text[from..].find("eyJ").map(|at| from + at) {
        let end = start
            + text[start..start + token_len(&text[start..])]
                .trim_end_matches('.')
                .len();
        let at_boundary = text[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_')));
        let parts = text[start..end].split('.').collect::<Vec<_>>();
        let signed = parts.len() == 3 && parts.iter().all(|part| !part.is_empty());
        let encrypted = parts.len() == 5 && parts.iter().enumerate().all(|(n, part)| n == 1 || !part.is_empty());
        if at_boundary && (signed || encrypted) {
            found.push(start..end);
        }
        from = end.max(start + "eyJ".len());
    }
    found
}

/// The password between `user:` and `@` in a URL such as `postgres://app:secret@db/app`, also one
/// that holds a raw `/`, `?`, `#` or `@`, as a hand-written URL may: it runs to the last `@` before
/// a space. A user name holds none of these. A port holds only digits, and an `@` behind it in the
/// query or fragment is no password's end, so `https://host:8080/?to=a@b` keeps its port. Where a
/// path holds an `@`, more of the URL is masked than needed.
fn url_passwords(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("://").map(|at| from + at) {
        let start = at + "://".len();
        let run = &text[start..start + text[start..].find(char::is_whitespace).unwrap_or(text.len() - start)];
        if let Some(colon) = run.find(':')
            && !run[..colon].contains(['/', '?', '#', '@'])
            && let Some(password_end) = run.rfind('@').filter(|end| *end > colon + 1)
        {
            let password = &run[colon + 1..password_end];
            let port = password
                .split(['/', '?', '#'])
                .next()
                .is_some_and(|first| !first.is_empty() && first.bytes().all(|byte| byte.is_ascii_digit()))
                && password.contains(['?', '#']);
            if !port && password != MASKED {
                found.push(start + colon + 1..start + password_end);
            }
        }
        from = start;
    }
    found
}

/// A prefix a service puts before its API keys, with the characters and the least length of what
/// follows it, as the service publishes them.
struct KeyPrefix {
    prefix: &'static str,
    is_key: fn(char) -> bool,
    least: usize,
}

impl KeyPrefix {
    const fn new(prefix: &'static str, is_key: fn(char) -> bool, least: usize) -> Self {
        Self { prefix, is_key, least }
    }
}

/// GitHub's and GitLab's tokens, Stripe's secret, restricted and webhook signing keys, AWS access key
/// IDs, Slack's tokens, Google's API keys, npm's and Hugging Face's tokens, and the keys of `OpenAI`
/// and Anthropic.
const KEY_PREFIXES: [KeyPrefix; 32] = [
    KeyPrefix::new("ghp_", is_alphanumeric, 30),
    KeyPrefix::new("gho_", is_alphanumeric, 30),
    KeyPrefix::new("ghu_", is_alphanumeric, 30),
    KeyPrefix::new("ghs_", is_alphanumeric, 30),
    KeyPrefix::new("ghr_", is_alphanumeric, 30),
    KeyPrefix::new("github_pat_", is_word_char, 22),
    KeyPrefix::new("glpat-", is_key_char, 20),
    KeyPrefix::new("sk_live_", is_alphanumeric, 16),
    KeyPrefix::new("sk_test_", is_alphanumeric, 16),
    KeyPrefix::new("sk_prod_", is_alphanumeric, 16),
    KeyPrefix::new("rk_live_", is_alphanumeric, 16),
    KeyPrefix::new("rk_test_", is_alphanumeric, 16),
    KeyPrefix::new("rk_prod_", is_alphanumeric, 16),
    KeyPrefix::new("whsec_", is_alphanumeric, 16),
    KeyPrefix::new("AKIA", is_upper_or_digit, 16),
    KeyPrefix::new("ASIA", is_upper_or_digit, 16),
    KeyPrefix::new("ABIA", is_upper_or_digit, 16),
    KeyPrefix::new("ACCA", is_upper_or_digit, 16),
    KeyPrefix::new("xoxb-", is_key_char, 10),
    KeyPrefix::new("xoxp-", is_key_char, 10),
    KeyPrefix::new("xoxa-", is_key_char, 10),
    KeyPrefix::new("xoxr-", is_key_char, 10),
    KeyPrefix::new("xoxs-", is_key_char, 10),
    KeyPrefix::new("xoxe-", is_key_char, 10),
    KeyPrefix::new("xapp-", is_key_char, 10),
    KeyPrefix::new("AIza", is_key_char, 35),
    KeyPrefix::new("npm_", is_alphanumeric, 36),
    KeyPrefix::new("hf_", is_alphanumeric, 34),
    KeyPrefix::new("sk-proj-", is_key_char, 20),
    KeyPrefix::new("sk-svcacct-", is_key_char, 20),
    KeyPrefix::new("sk-admin-", is_key_char, 20),
    KeyPrefix::new("sk-ant-", is_key_char, 20),
];

/// What follows the prefix of an API key, such as `ghp_…` or `AKIA…`; the prefix stays, as it
/// tells which service's key leaked. Only at the start of a word, also one after an encoded
/// character such as `%3D` or an escaped one such as `\n`, and only as long as the service's keys
/// are, so `my_ghp_x` and `AKIA` alone stay as written.
fn prefixed_keys(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for KeyPrefix { prefix, is_key, least } in KEY_PREFIXES {
        let mut from = 0;
        while let Some(at) = text[from..].find(prefix).map(|at| from + at) {
            let start = at + prefix.len();
            let end = start + text[start..].find(|c: char| !is_key(c)).unwrap_or(text.len() - start);
            let at_boundary = starts_a_word(&text[..at]);
            if at_boundary && end - start >= least {
                found.push(start..end);
            }
            from = end;
        }
    }
    found.sort_by_key(|range| range.start);
    found
}

/// Whether what follows `before` starts a word: nothing of a key before it, or a percent-encoded
/// character (`%3D`) or an escaped one (`\n`, `\t`, `\r`) right before it.
fn starts_a_word(before: &str) -> bool {
    let bytes = before.as_bytes();
    let encoded = matches!(bytes, [.., b'%', high, low] if high.is_ascii_hexdigit() && low.is_ascii_hexdigit());
    let escaped = matches!(bytes, [.., b'\\', b'n' | b't' | b'r']);
    encoded || escaped || before.chars().next_back().is_none_or(|c| !is_key_char(c))
}

/// `text` with each word that is a path, such as the one in the line that ends a request
/// (`GET /reset-password/… 200`), masked as [`mask_token_segments`] does.
pub(crate) fn mask_token_segments_in_paths(text: &mut String) {
    let words: Vec<Cow<'_, str>> = text
        .split(' ')
        .map(|word| {
            if word.starts_with('/') {
                masked_path(word)
            } else {
                Cow::Borrowed(word)
            }
        })
        .collect();
    if words.iter().any(|word| matches!(word, Cow::Owned(_))) {
        *text = words.join(" ");
    }
}

/// `path` with each segment that looks like a token as `[masked]`, such as the one of
/// `/reset-password/9f86d081884c7d659a2feaa0c55ad015`: a run of at least
/// [`TOKEN_SEGMENT_RUN`] letters and digits that has both. A slug's words, a number and a UUID,
/// whose longest run is twelve, stay as written.
pub(crate) fn mask_token_segments(path: &mut String) {
    if let Cow::Owned(masked) = masked_path(path) {
        *path = masked;
    }
}

fn masked_path(path: &str) -> Cow<'_, str> {
    if !path.split('/').any(is_token_segment) {
        return Cow::Borrowed(path);
    }
    let segments: Vec<&str> = path
        .split('/')
        .map(|segment| if is_token_segment(segment) { MASKED } else { segment })
        .collect();
    Cow::Owned(segments.join("/"))
}

/// The least run of letters and digits in a path segment that is taken for a token.
const TOKEN_SEGMENT_RUN: usize = 16;

fn is_token_segment(segment: &str) -> bool {
    segment.split(|c: char| !c.is_ascii_alphanumeric()).any(|run| {
        run.len() >= TOKEN_SEGMENT_RUN
            && run.bytes().any(|byte| byte.is_ascii_digit())
            && run.bytes().any(|byte| byte.is_ascii_alphabetic())
    })
}

fn is_alphanumeric(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_upper_or_digit(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit()
}

/// The characters of the keys above: letters, digits, `-` and `_`.
fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
}

/// Where the spaces that start at `at` in `text` end.
fn after_spaces(text: &str, at: usize) -> usize {
    at + text[at..].len() - text[at..].trim_start_matches(' ').len()
}

fn token_len(text: &str) -> usize {
    text.find(|c: char| !is_token_char(c)).unwrap_or(text.len())
}

/// The characters of a bearer token (RFC 6750 §2.1) and of base64url.
fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~' | '+' | '/' | '=')
}

#[cfg(test)]
mod tests {
    use super::{KEY_PREFIXES, joined, mask_token_segments, mask_token_segments_in_paths, scrub};

    fn scrubbed(text: &str) -> String {
        let mut text = text.to_owned();
        scrub(&mut text);
        text
    }

    #[test]
    fn a_bearer_token_is_masked_in_any_case() {
        assert_eq!(
            scrubbed("sent Authorization: Bearer abc123def456ghi to the API"),
            "sent Authorization: Bearer [masked] to the API"
        );
        assert_eq!(scrubbed("bearer  pat_12_abcdefgh"), "bearer  [masked]");
        assert_eq!(scrubbed("the bearer of bad news"), "the bearer of bad news");
    }

    #[test]
    fn a_bearer_token_after_the_scheme_written_twice_is_masked() {
        assert_eq!(
            scrubbed("Authorization: Bearer Bearer abc123def456ghi"),
            "Authorization: Bearer Bearer [masked]"
        );
        assert_eq!(
            scrubbed("the bearer bearer of bad news"),
            "the bearer bearer of bad news"
        );
    }

    #[test]
    fn basic_credentials_after_the_scheme_written_twice_are_masked() {
        assert_eq!(
            scrubbed("Authorization: Basic Basic dXNlcjpvbmU="),
            "Authorization: Basic Basic [masked]"
        );
        assert_eq!(scrubbed("a basic basic idea"), "a basic basic idea");
    }

    #[test]
    fn every_bearer_token_in_a_text_is_masked() {
        assert_eq!(
            scrubbed("Bearer abc123def456ghi, then Bearer jkl789mno012pqr"),
            "Bearer [masked], then Bearer [masked]"
        );
    }

    #[test]
    fn every_basic_credential_in_a_text_is_masked() {
        assert_eq!(
            scrubbed("Authorization: Basic dXNlcjpvbmU= and Authorization: Basic dXNlcjp0d28="),
            "Authorization: Basic [masked] and Authorization: Basic [masked]"
        );
    }

    #[test]
    fn a_json_web_token_is_masked() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl";
        assert_eq!(scrubbed(&format!("token={jwt}; next")), "token=[masked]; next");
        assert_eq!(scrubbed("keyJam is no token"), "keyJam is no token");
        assert_eq!(scrubbed("eyJ.only"), "eyJ.only");
    }

    #[test]
    fn a_json_web_token_at_the_end_of_a_sentence_and_an_encrypted_one_are_masked() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl";
        assert_eq!(scrubbed(&format!("rejected token {jwt}.")), "rejected token [masked].");
        let jwe = "eyJhbGciOiJkaXIiLCJlbmMiOiJBMjU2R0NNIn0..aXY.Y2lwaGVy.dGFn";
        assert_eq!(scrubbed(&format!("got {jwe} back")), "got [masked] back");
        assert_eq!(scrubbed("eyJa.b.c.d"), "eyJa.b.c.d");
    }

    #[test]
    fn basic_credentials_are_masked_after_the_header_only() {
        assert_eq!(
            scrubbed("Authorization: Basic YWRhOmh1bnRlcjI= sent"),
            "Authorization: Basic [masked] sent"
        );
        assert_eq!(
            scrubbed("authorization:basic YWRhOmh1bnRlcjI="),
            "authorization:basic [masked]"
        );
        assert_eq!(
            scrubbed(r#"headers: {"authorization": "Basic YWRhOmh1bnRlcjI="}"#),
            r#"headers: {"authorization": "Basic [masked]"}"#
        );
        assert_eq!(scrubbed("a basic configuration"), "a basic configuration");
    }

    #[test]
    fn a_private_key_is_masked_to_its_end_or_the_end_of_the_text() {
        let key = "-----BEGIN RSA PRIVATE KEY-----\nMIIB\n-----END RSA PRIVATE KEY-----";
        assert_eq!(scrubbed(&format!("key {key} loaded")), "key [masked] loaded");
        assert_eq!(scrubbed("cut -----BEGIN PRIVATE KEY-----\nMIIB"), "cut [masked]");
        let certificate = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----";
        assert_eq!(scrubbed(certificate), certificate);
    }

    #[test]
    fn the_password_of_a_url_is_masked_and_the_rest_kept() {
        assert_eq!(
            scrubbed("connecting to postgres://app:s3cret@db:5432/app failed"),
            "connecting to postgres://app:[masked]@db:5432/app failed"
        );
        assert_eq!(
            scrubbed("https://user@example.com/a:b@c and https://example.com"),
            "https://user@example.com/a:b@c and https://example.com"
        );
        assert_eq!(
            scrubbed("postgres://app:pa/ss@db/app"),
            "postgres://app:[masked]@db/app"
        );
        assert_eq!(scrubbed("redis://:p?w#d@cache:6379"), "redis://:[masked]@cache:6379");
        assert_eq!(scrubbed("mysql://app:p@ss@db"), "mysql://app:[masked]@db");
        assert_eq!(
            scrubbed("postgres://app:2024/pw@db/app"),
            "postgres://app:[masked]@db/app"
        );
        assert_eq!(
            scrubbed("https://example.com:8080/invite?to=ada@example.com"),
            "https://example.com:8080/invite?to=ada@example.com"
        );
    }

    #[test]
    fn overlapping_ranges_are_joined_and_the_rest_kept_in_order() {
        assert_eq!(joined(vec![9..20, 0..4, 12..15, 3..6, 20..22]), [0..6, 9..20, 20..22]);
        assert_eq!(joined(Vec::new()), Vec::<std::ops::Range<usize>>::new());
    }

    #[test]
    fn a_url_in_the_password_of_a_url_is_masked_with_it() {
        assert_eq!(
            scrubbed("GET /a://b:c/d://e:a-long-password-of-a-person@f 404"),
            "GET /a://b:[masked]@f 404"
        );
        // The outer password runs to the last `@`, so it holds the inner one: neither shows.
        assert_eq!(scrubbed("x://u:one@h/y://v:two@k"), "x://u:[masked]@k");
        // Behind a port, the inner URL's password is masked on its own.
        assert_eq!(
            scrubbed("https://host:8080/?next=postgres://app:secret@db/app"),
            "https://host:8080/?next=postgres://app:[masked]@db/app"
        );
    }

    #[test]
    fn a_text_without_secrets_and_one_masked_before_stay_as_they_are() {
        for text in [
            "",
            "signed in",
            "Bearer [masked]",
            "postgres://app:[masked]@db/app",
            "ünïcödé eyJ",
        ] {
            assert_eq!(scrubbed(text), text);
        }
    }

    #[test]
    fn an_api_key_is_masked_after_its_prefix() {
        let keys = [
            (concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a"), "ghp_"),
            (concat!("gho_", "16C7e42F292c6912E7710c838347Ae178B4a"), "gho_"),
            (concat!("ghu_", "16C7e42F292c6912E7710c838347Ae178B4a"), "ghu_"),
            (concat!("ghs_", "16C7e42F292c6912E7710c838347Ae178B4a"), "ghs_"),
            (concat!("ghr_", "16C7e42F292c6912E7710c838347Ae178B4a"), "ghr_"),
            (concat!("sk_test_", "4eC39HqLyjWDarjtT1zdp7dc"), "sk_test_"),
            (concat!("rk_live_", "26PHem9AhJZvU623DfE1x4sd"), "rk_live_"),
            (concat!("rk_prod_", "26PHem9AhJZvU623DfE1x4sd"), "rk_prod_"),
            (
                concat!("xoxp-", "17653672481-19874698323-pdFZKVeTuE8sk7oOcBrzbqgy"),
                "xoxp-",
            ),
            (concat!("xoxr-", "2-abcdefghijklmnop"), "xoxr-"),
            (concat!("xoxs-", "2-abcdefghijklmnop"), "xoxs-"),
            (
                concat!("github_pat_", "11ABCDEFG0123456789_abcdefghijklmnopqrstuvwxyz"),
                "github_pat_",
            ),
            (concat!("sk_live_", "4eC39HqLyjWDarjtT1zdp7dc"), "sk_live_"),
            (concat!("rk_test_", "26PHem9AhJZvU623DfE1x4sd"), "rk_test_"),
            (concat!("whsec_", "MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw"), "whsec_"),
            (concat!("AKIA", "IOSFODNN7EXAMPLE"), "AKIA"),
            (concat!("ASIA", "Y34FZKBOKMUTVV7A"), "ASIA"),
            (
                concat!("xoxb-", "17653672481-19874698323-pdFZKVeTuE8sk7oOcBrzbqgy"),
                "xoxb-",
            ),
            (concat!("AIza", "SyDaGmWKa4JsXZ-HjGw7ISLn_3namBGewQe"), "AIza"),
            (concat!("sk-proj-", "Abc123_def456-GHI789jklMNO"), "sk-proj-"),
            (concat!("sk-ant-", "api03-Abc123def456GHI789jkl"), "sk-ant-"),
            (concat!("sk_prod_", "4eC39HqLyjWDarjtT1zdp7dc"), "sk_prod_"),
            (concat!("ABIA", "IOSFODNN7EXAMPLE"), "ABIA"),
            (concat!("ACCA", "IOSFODNN7EXAMPLE"), "ACCA"),
            (
                concat!("xapp-", "1-A0123456789-0123456789012-abcdef0123456789"),
                "xapp-",
            ),
            (concat!("xoxe-", "1-abcdefghijklmnop"), "xoxe-"),
            (concat!("xoxa-", "2-abcdefghijklmnop"), "xoxa-"),
            (concat!("sk-svcacct-", "Abc123def456GHI789jklmno"), "sk-svcacct-"),
            (concat!("sk-admin-", "Abc123def456GHI789jklmno"), "sk-admin-"),
            (concat!("glpat-", "abcdefghij0123456789"), "glpat-"),
            (concat!("npm_", "abcdefghijklmnopqrstuvwxyz0123456789"), "npm_"),
            (concat!("hf_", "abcdefghijklmnopqrstuvwxyzABCDEFGH"), "hf_"),
        ];
        for (key, kept) in keys {
            assert_eq!(
                scrubbed(&format!("key={key} refused")),
                format!("key={kept}[masked] refused"),
                "{key}"
            );
        }
        // Each entry of the table is written out once here, so a typo in either shows.
        for prefix in KEY_PREFIXES.map(|key| key.prefix) {
            assert!(keys.iter().any(|(_, kept)| *kept == prefix), "{prefix}");
        }
    }

    #[test]
    fn an_api_key_after_an_encoded_or_escaped_character_is_masked() {
        let key = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");
        for (text, masked) in [
            (format!("token%3D{key}"), "token%3Dghp_[masked]"),
            (format!("%22{key}%22"), "%22ghp_[masked]%22"),
            (format!("a%20{key}"), "a%20ghp_[masked]"),
            (format!(r#""line\n{key}""#), r#""line\nghp_[masked]""#),
            (format!(r"tab\t{key}"), r"tab\tghp_[masked]"),
            (format!(r"cr\r{key}"), r"cr\rghp_[masked]"),
        ] {
            assert_eq!(scrubbed(&text), masked);
        }
        assert_eq!(scrubbed(&format!("x%2{key}")), format!("x%2{key}"));
        assert_eq!(scrubbed(&format!("x%zz{key}")), format!("x%zz{key}"));
    }

    #[test]
    fn a_word_that_only_starts_like_an_api_key_stays() {
        for text in [
            concat!("my_ghp_", "16C7e42F292c6912E7710c838347Ae178B4a"),
            "ghp_short",
            "sk_live_",
            "AKIA alone",
            concat!("AKIA", "lowercase1234567"),
            concat!("task_live_", "4eC39HqLyjWDarjtT1zdp7dc"),
            "the sk-ant-hill",
            "xoxb-1",
        ] {
            assert_eq!(scrubbed(text), text);
        }
    }

    fn path_masked(path: &str) -> String {
        let mut path = path.to_owned();
        mask_token_segments(&mut path);
        path
    }

    #[test]
    fn a_segment_of_a_path_that_looks_like_a_token_is_masked() {
        assert_eq!(
            path_masked("/reset-password/9f86d081884c7d659a2feaa0c55ad015a3bf4f1b"),
            "/reset-password/[masked]"
        );
        assert_eq!(
            path_masked("/invite/Xk2_pQ9rT4vW8yZ1aB3cD5eF/accept"),
            "/invite/[masked]/accept"
        );
        assert_eq!(path_masked("/files/0123456789abcdef0123.pdf"), "/files/[masked]");
    }

    #[test]
    fn a_run_of_sixteen_letters_and_digits_is_a_token_and_one_of_fifteen_isnt() {
        assert_eq!(path_masked("/t/abcdef012345678"), "/t/abcdef012345678");
        assert_eq!(path_masked("/t/abcdef0123456789"), "/t/[masked]");
        assert_eq!(path_masked("/t/abcdef012345678-x"), "/t/abcdef012345678-x");
    }

    #[test]
    fn a_path_in_a_line_is_masked_and_the_rest_of_the_line_kept() {
        let mut line = "GET /reset-password/9f86d081884c7d659a2feaa0c55ad015 200 1.8ms".to_owned();
        mask_token_segments_in_paths(&mut line);
        assert_eq!(line, "GET /reset-password/[masked] 200 1.8ms");
        let mut line = "GET /orders/12 200 abcdef0123456789abc".to_owned();
        mask_token_segments_in_paths(&mut line);
        assert_eq!(line, "GET /orders/12 200 abcdef0123456789abc");
    }

    #[test]
    fn a_path_of_words_numbers_and_ids_stays() {
        for path in [
            "/",
            "/orders/123456789012345678901",
            "/orders/550e8400-e29b-41d4-a716-446655440000",
            "/blog/how-to-write-2024-edition-number-12",
            "/settings/two-factor-authentication",
            "/internationalization",
        ] {
            assert_eq!(path_masked(path), path);
        }
    }
}
