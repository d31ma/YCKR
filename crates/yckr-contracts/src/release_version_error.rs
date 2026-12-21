use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseVersionError {
    text: String,
    reason: &'static str,
}

impl ReleaseVersionError {
    pub fn new(text: &str, reason: &'static str) -> Self {
        Self {
            text: text.to_owned(),
            reason,
        }
    }

    pub fn reason(&self) -> &'static str {
        self.reason
    }
}

impl fmt::Display for ReleaseVersionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "release version `{}` is not valid: {}; use YY.MM.WW.DD, YY.MM.WWDD or the old YY.WW.DD, with an optional -N",
            self.text, self.reason
        )
    }
}

impl std::error::Error for ReleaseVersionError {}
