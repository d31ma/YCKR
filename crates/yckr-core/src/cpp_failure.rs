use crate::failure::Failure;
use crate::failure::{diagnostic, source_span};
use std::path::Path;
use yckr_diagnostics::DiagnosticCode;

pub struct CppFailure;

impl CppFailure {
    pub const UNREADABLE: u16 = 1371;
    pub const PENDING: u16 = 1372;
    const HELP: &'static str = "C++ Tac and Yon files are header-only .hpp files with one class each (ADR 0099). yckr markers are PascalCase standard attributes such as `class [[Service]] OrderService`, `[[Needs]] OrderStore& orders;` and `class [[RequestRoute(\"/orders\")]] OrderController`.";

    pub fn unreadable(path: &Path, at: usize, message: &str) -> Failure {
        Self::coded(Failure::yckr_code(Self::UNREADABLE), path, at, message)
    }

    pub fn pending(path: &Path, at: usize, message: &str) -> Failure {
        Self::coded(Failure::yckr_code(Self::PENDING), path, at, message)
    }

    pub fn coded(code: DiagnosticCode, path: &Path, at: usize, message: &str) -> Failure {
        let portable = path.to_string_lossy().replace('\\', "/");
        Failure::one(diagnostic(
            code,
            format!("{message} ({portable})"),
            Some(String::from(Self::HELP)),
            source_span(&portable, at, at + 1),
        ))
    }
}
