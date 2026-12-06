use yckr_core::failure::Failure;
use yckr_diagnostics::{Diagnostic, DiagnosticCode, Severity};

pub struct CliFailure;

impl CliFailure {
    #[must_use]
    pub fn create(number: u16, message: impl Into<String>, help: impl Into<String>) -> Failure {
        Self::coded(Failure::yckr_code(number), message, help)
    }

    #[must_use]
    pub fn coded(
        code: DiagnosticCode,
        message: impl Into<String>,
        help: impl Into<String>,
    ) -> Failure {
        Failure::one(Diagnostic {
            code,
            severity: Severity::Error,
            message: message.into(),
            help: Some(help.into()),
            spans: Vec::new(),
        })
    }
}
