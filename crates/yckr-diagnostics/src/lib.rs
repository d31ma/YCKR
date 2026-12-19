use core::fmt;
use core::str::FromStr;
use serde::{Deserialize, Serialize};

mod product;

pub use product::Product;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DiagnosticCode {
    product: Product,
    digits: [u8; 4],
}

impl DiagnosticCode {
    const LARGEST_NUMBER: u16 = 9_999;
    const PREFIX_LENGTH: usize = 2;
    const TEXT_LENGTH: usize = 6;

    pub(crate) const fn of(product: Product, number: u16) -> Option<Self> {
        if number > Self::LARGEST_NUMBER {
            return None;
        }

        Some(Self {
            product,
            digits: [
                b'0' + ((number / 1_000) % 10) as u8,
                b'0' + ((number / 100) % 10) as u8,
                b'0' + ((number / 10) % 10) as u8,
                b'0' + (number % 10) as u8,
            ],
        })
    }

    #[must_use]
    pub const fn product(self) -> Product {
        self.product
    }

    #[must_use]
    pub const fn number(self) -> u16 {
        ((self.digits[0] - b'0') as u16 * 1_000)
            + ((self.digits[1] - b'0') as u16 * 100)
            + ((self.digits[2] - b'0') as u16 * 10)
            + (self.digits[3] - b'0') as u16
    }

    fn digits_from(text: &[u8]) -> Result<[u8; 4], InvalidDiagnosticCode> {
        let digits: [u8; 4] = text.try_into().map_err(|_| InvalidDiagnosticCode)?;
        if !digits.iter().all(u8::is_ascii_digit) {
            return Err(InvalidDiagnosticCode);
        }
        Ok(digits)
    }
}

impl fmt::Display for DiagnosticCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = core::str::from_utf8(&self.digits).map_err(|_| fmt::Error)?;
        write!(formatter, "{}{digits}", self.product.prefix())
    }
}

impl FromStr for DiagnosticCode {
    type Err = InvalidDiagnosticCode;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let bytes = value.as_bytes();
        if bytes.len() != Self::TEXT_LENGTH {
            return Err(InvalidDiagnosticCode);
        }

        let (prefix, digits) = bytes.split_at(Self::PREFIX_LENGTH);
        let product = Product::from_prefix(prefix).ok_or(InvalidDiagnosticCode)?;
        let digits = Self::digits_from(digits)?;
        Ok(Self { product, digits })
    }
}

impl From<DiagnosticCode> for String {
    fn from(code: DiagnosticCode) -> Self {
        code.to_string()
    }
}

impl TryFrom<String> for DiagnosticCode {
    type Error = InvalidDiagnosticCode;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidDiagnosticCode;

impl fmt::Display for InvalidDiagnosticCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .write_str("diagnostic code must be KW, KY, YC or BY followed by four ASCII digits")
    }
}

impl std::error::Error for InvalidDiagnosticCode {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Information,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub file: String,
    pub start: u64,
    pub end: u64,
}

impl SourceSpan {
    pub fn new(file: impl Into<String>, start: u64, end: u64) -> Result<Self, InvalidSourceSpan> {
        let file = file.into();
        if file.is_empty() || file.starts_with('/') || file.contains('\\') || start > end {
            return Err(InvalidSourceSpan);
        }

        Ok(Self { file, start, end })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidSourceSpan;

impl fmt::Display for InvalidSourceSpan {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .write_str("source span needs a project-relative forward-slash path and start <= end")
    }
}

impl std::error::Error for InvalidSourceSpan {}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    pub spans: Vec<SourceSpan>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub contract_version: u8,
    pub diagnostics: Vec<Diagnostic>,
}

impl DiagnosticReport {
    pub const CONTRACT_VERSION: u8 = 2;

    #[must_use]
    pub const fn v2(diagnostics: Vec<Diagnostic>) -> Self {
        Self {
            contract_version: Self::CONTRACT_VERSION,
            diagnostics,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Diagnostic, DiagnosticCode, DiagnosticReport, Product, Severity, SourceSpan};

    fn parsed(text: &str) -> Option<(Product, u16)> {
        text.parse::<DiagnosticCode>()
            .ok()
            .map(|code| (code.product(), code.number()))
    }

    #[test]
    fn each_product_prefix_round_trips() {
        assert_eq!(parsed("KW1302"), Some((Product::Kwyckr, 1302)));
        assert_eq!(parsed("KY2205"), Some((Product::Kyckr, 2205)));
        assert_eq!(parsed("YC0042"), Some((Product::Yckr, 42)));
        assert_eq!(parsed("BY0001"), Some((Product::Byckr, 1)));
        assert_eq!(parsed("HY0001"), Some((Product::Hyckr, 1)));
    }

    #[test]
    fn each_product_writes_its_own_prefix() {
        assert_eq!(
            Product::Kwyckr.code(1302).map(String::from).as_deref(),
            Some("KW1302")
        );
        assert_eq!(
            Product::Kyckr.code(1302).map(String::from).as_deref(),
            Some("KY1302")
        );
        assert_eq!(
            Product::Yckr.code(1302).map(String::from).as_deref(),
            Some("YC1302")
        );
        assert_eq!(
            Product::Byckr.code(1302).map(String::from).as_deref(),
            Some("BY1302")
        );
        assert_eq!(
            Product::Hyckr.code(1302).map(String::from).as_deref(),
            Some("HY1302")
        );
    }

    #[test]
    fn the_same_number_from_two_products_is_two_codes() {
        assert_ne!(Product::Kwyckr.code(1302), Product::Yckr.code(1302));
    }

    #[test]
    fn an_old_ty_code_has_no_alias() {
        assert_eq!(parsed("TY1302"), None);
    }

    #[test]
    fn diagnostic_codes_reject_unstable_shapes() {
        assert_eq!(parsed("42"), None);
        assert_eq!(parsed("YC42"), None);
        assert_eq!(parsed("yc0042"), None);
        assert_eq!(parsed("YC-042"), None);
        assert_eq!(parsed("YC00420"), None);
        assert_eq!(parsed("YC00A2"), None);
        assert_eq!(parsed("XX0042"), None);
        assert_eq!(parsed("Y\u{e9}042"), None);
    }

    #[test]
    fn diagnostic_codes_construct_and_serialize() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(Product::Yckr.code(7).map(DiagnosticCode::number), Some(7));
        assert_eq!(
            Product::Yckr.code(9_999).map(String::from),
            Some(String::from("YC9999"))
        );
        assert_eq!(Product::Yckr.code(10_000), None);

        let serialized = serde_json::to_string(&"YC0042".parse::<DiagnosticCode>()?)?;
        assert_eq!(serialized, r#""YC0042""#);
        let deserialized: DiagnosticCode = serde_json::from_str(&serialized)?;
        assert_eq!(deserialized.number(), 42);
        assert!(serde_json::from_str::<DiagnosticCode>(r#""TY0042""#).is_err());
        Ok(())
    }

    #[test]
    fn validation_errors_are_actionable() {
        let code_error = "bad"
            .parse::<DiagnosticCode>()
            .err()
            .map(|error| error.to_string());
        assert_eq!(
            code_error.as_deref(),
            Some("diagnostic code must be KW, KY, YC or BY followed by four ASCII digits")
        );

        let span_error = SourceSpan::new("", 0, 0)
            .err()
            .map(|error| error.to_string());
        assert_eq!(
            span_error.as_deref(),
            Some("source span needs a project-relative forward-slash path and start <= end")
        );
    }

    #[test]
    fn source_spans_require_portable_relative_paths() {
        assert!(SourceSpan::new("client/pages/tac.html", 4, 8).is_ok());
        assert!(SourceSpan::new("", 4, 8).is_err());
        assert!(SourceSpan::new("/client/pages/tac.html", 4, 8).is_err());
        assert!(SourceSpan::new(r"client\pages\tac.html", 4, 8).is_err());
        assert!(SourceSpan::new("client/pages/tac.html", 8, 4).is_err());
    }

    #[test]
    fn complete_diagnostics_have_a_stable_wire_shape() -> Result<(), Box<dyn std::error::Error>> {
        let diagnostic = Diagnostic {
            code: "YC0042".parse()?,
            severity: Severity::Warning,
            message: String::from("A fallback is required."),
            help: Some(String::from("Register a native adapter.")),
            spans: vec![SourceSpan::new("client/pages/tac.html", 4, 8)?],
        };

        let serialized = serde_json::to_string(&diagnostic)?;
        let decoded: Diagnostic = serde_json::from_str(&serialized)?;
        assert_eq!(decoded, diagnostic);
        assert!(serde_json::to_string(&Severity::Error)?.contains("error"));
        assert!(serde_json::to_string(&Severity::Information)?.contains("information"));
        let report = DiagnosticReport::v2(vec![diagnostic]);
        assert_eq!(serde_json::to_value(report)?["contract_version"], 2);
        Ok(())
    }
}
