//! Secrets that a text gives away by their shape, whatever the field holding it is called: a
//! bearer token, a JSON Web Token, a private key in PEM, and the password of a URL. A field whose
//! name suggests a secret is masked whole before this; here the rest of a text stays readable.

use std::ops::Range;

use crate::collector::MASKED;

/// `text` with every secret it shows by its shape replaced by `[masked]`.
pub(crate) fn scrub(text: &mut String) {
    for find in [private_keys, bearer_tokens, json_web_tokens, url_passwords] {
        let found = find(text);
        for range in found.into_iter().rev() {
            text.replace_range(range, MASKED);
        }
    }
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
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find("bearer ").map(|at| from + at) {
        let start = at + "bearer ".len();
        let start = start + text[start..].len() - text[start..].trim_start_matches(' ').len();
        let end = start + token_len(&text[start..]);
        if end - start >= 8 && &text[start..end] != MASKED {
            found.push(start..end);
        }
        from = end.max(start);
    }
    found
}

/// Three base64url parts joined by dots, the first a JSON object (`eyJ`): a JSON Web Token.
fn json_web_tokens(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = text[from..].find("eyJ").map(|at| from + at) {
        let end = start + token_len(&text[start..]);
        let at_boundary = text[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_')));
        let parts = text[start..end].split('.').collect::<Vec<_>>();
        if at_boundary && parts.len() == 3 && parts.iter().all(|part| !part.is_empty()) {
            found.push(start..end);
        }
        from = end.max(start + "eyJ".len());
    }
    found
}

/// The password between `user:` and `@` in a URL such as `postgres://app:secret@db/app`.
fn url_passwords(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("://").map(|at| from + at) {
        let authority_start = at + "://".len();
        let authority_len = text[authority_start..]
            .find(|c: char| matches!(c, '/' | '?' | '#') || c.is_whitespace())
            .unwrap_or(text.len() - authority_start);
        let authority = &text[authority_start..authority_start + authority_len];
        if let Some(user_end) = authority.rfind('@')
            && let Some(colon) = authority[..user_end].find(':')
            && colon + 1 < user_end
            && &authority[colon + 1..user_end] != MASKED
        {
            found.push(authority_start + colon + 1..authority_start + user_end);
        }
        from = authority_start;
    }
    found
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
    use super::scrub;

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
    fn a_json_web_token_is_masked() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl";
        assert_eq!(scrubbed(&format!("token={jwt}; next")), "token=[masked]; next");
        assert_eq!(scrubbed("keyJam is no token"), "keyJam is no token");
        assert_eq!(scrubbed("eyJ.only"), "eyJ.only");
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
}
