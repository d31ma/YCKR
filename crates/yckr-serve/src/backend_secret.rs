use axum::http::HeaderValue;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use std::fmt;
use yckr_core::failure::Failure;
use yckr_core::failure::diagnostic;

pub struct BackendSecret {
    value: String,
}

impl BackendSecret {
    pub const HEADER: &'static str = "x-yckr-backend-secret";
    const BYTES: usize = 32;
    const HIDDEN: &'static str = "BackendSecret(<hidden>)";

    pub fn fresh() -> Result<Self, Failure> {
        let mut entropy = [0_u8; Self::BYTES];
        getrandom::fill(&mut entropy).map_err(|_| Self::unavailable())?;
        Ok(Self {
            value: URL_SAFE_NO_PAD.encode(entropy),
        })
    }

    #[must_use]
    pub fn from_text(value: String) -> Self {
        Self { value }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.value
    }

    #[must_use]
    pub fn header_value(&self) -> HeaderValue {
        let mut value =
            HeaderValue::from_str(&self.value).unwrap_or_else(|_| HeaderValue::from_static(""));
        value.set_sensitive(true);
        value
    }

    pub fn matches(&self, supplied: Option<&HeaderValue>) -> bool {
        let supplied = supplied.map_or(&[][..], HeaderValue::as_bytes);
        Self::constant_time_equal(supplied, self.value.as_bytes())
    }

    fn constant_time_equal(supplied: &[u8], expected: &[u8]) -> bool {
        let difference = supplied.iter().zip(expected).fold(
            0_u8,
            |difference, (supplied_byte, expected_byte)| {
                difference | (supplied_byte ^ expected_byte)
            },
        );
        [supplied.len() == expected.len(), difference == 0] == [true, true]
    }

    fn unavailable() -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(1302),
            "Cannot create the secret that the development server shares with its backend.",
            None,
            None,
        ))
    }
}

impl fmt::Debug for BackendSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(Self::HIDDEN)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::BackendSecret;
    use axum::http::HeaderValue;
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    #[test]
    fn a_fresh_secret_is_32_random_bytes_in_base64_and_new_each_time() {
        let first = BackendSecret::fresh().expect("secret");
        let second = BackendSecret::fresh().expect("secret");
        let bytes = URL_SAFE_NO_PAD.decode(first.text()).expect("base64");
        assert_eq!(bytes.len(), 32);
        assert_ne!(first.text(), second.text());
    }

    #[test]
    fn only_the_same_secret_matches() {
        let secret = BackendSecret::from_text(String::from("abc123"));
        assert!(secret.matches(Some(&HeaderValue::from_static("abc123"))));
        assert!(!secret.matches(Some(&HeaderValue::from_static("abc124"))));
        assert!(!secret.matches(Some(&HeaderValue::from_static("abc12"))));
        assert!(!secret.matches(Some(&HeaderValue::from_static("abc1234"))));
        assert!(!secret.matches(None));
    }

    #[test]
    fn the_secret_never_shows_in_debug_output_and_its_header_is_sensitive() {
        let secret = BackendSecret::from_text(String::from("do-not-print"));
        assert_eq!(format!("{secret:?}"), "BackendSecret(<hidden>)");
        assert!(secret.header_value().is_sensitive());
    }
}
