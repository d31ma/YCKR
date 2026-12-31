use crate::joined_text::JoinedText;
use crate::portable_path::PortablePath;
use crate::source_places::SourcePlaces;
use std::fmt;
use std::path::Path;
use yckr_diagnostics::{
    Diagnostic, DiagnosticCode, DiagnosticReport, Product, Severity, SourceSpan,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Failure {
    diagnostics: Vec<Diagnostic>,
    places: Option<SourcePlaces>,
    counted: Option<String>,
}

impl Failure {
    #[must_use]
    pub fn one(diagnostic: Diagnostic) -> Self {
        Self {
            diagnostics: vec![diagnostic],
            places: None,
            counted: None,
        }
    }

    #[must_use]
    pub fn new(diagnostics: Vec<Diagnostic>) -> Self {
        debug_assert!(!diagnostics.is_empty());
        Self {
            diagnostics,
            places: None,
            counted: None,
        }
    }

    #[must_use]
    pub fn located(mut self, root: &Path) -> Self {
        self.places = Some(SourcePlaces::read(root, &self.diagnostics));
        self
    }

    #[must_use]
    pub fn counted_in(mut self, text: &str) -> Self {
        self.counted.get_or_insert_with(|| text.to_owned());
        self
    }

    #[must_use]
    pub fn placed_in(mut self, file: &str, source: &str) -> Self {
        let counted = self.counted.take().unwrap_or_else(|| source.to_owned());
        let joined = JoinedText::new(&counted, source);
        self.diagnostics
            .iter_mut()
            .flat_map(|diagnostic| &mut diagnostic.spans)
            .filter(|span| span.file == file)
            .for_each(|span| Self::place_span(span, &joined));
        self
    }

    fn place_span(span: &mut SourceSpan, joined: &JoinedText<'_>) {
        let found = joined.in_file(span.start as usize..span.end as usize);
        let place = found.unwrap_or_default();
        span.start = place.start as u64;
        span.end = place.end as u64;
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    #[must_use]
    pub fn yckr_code(number: u16) -> DiagnosticCode {
        Product::Yckr.code(number).unwrap_or_else(|| unreachable!())
    }

    #[must_use]
    pub fn report(&self) -> DiagnosticReport {
        DiagnosticReport::v2(self.diagnostics.clone())
    }

    fn place(&self, span: &SourceSpan) -> String {
        if SourcePlaces::names_whole_file(span) {
            return span.file.clone();
        }
        self.places.as_ref().map_or_else(
            || format!("{}:{}..{}", span.file, span.start, span.end),
            |places| places.place(span),
        )
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, diagnostic) in self.diagnostics.iter().enumerate() {
            if index > 0 {
                writeln!(formatter)?;
            }
            writeln!(
                formatter,
                "{}[{}]: {}",
                severity_label(diagnostic.severity),
                diagnostic.code,
                diagnostic.message
            )?;
            for span in &diagnostic.spans {
                writeln!(formatter, "  --> {}", self.place(span))?;
            }
            if let Some(help) = &diagnostic.help {
                writeln!(formatter, "  help: {help}")?;
            }
        }
        Ok(())
    }
}

impl std::error::Error for Failure {}

pub fn diagnostic(
    code: DiagnosticCode,
    message: impl Into<String>,
    help: Option<String>,
    span: Option<SourceSpan>,
) -> Diagnostic {
    Diagnostic {
        code,
        severity: Severity::Error,
        message: message.into(),
        help,
        spans: span.into_iter().collect(),
    }
}

pub fn source_span(file: &str, start: usize, end: usize) -> Option<SourceSpan> {
    if Path::new(file).is_absolute() {
        return None;
    }
    SourceSpan::new(PortablePath::file_text(file), start as u64, end as u64).ok()
}

const fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Information => "information",
    }
}

#[cfg(test)]
mod tests {
    use super::{Failure, Path, diagnostic, source_span};
    use yckr_diagnostics::{Diagnostic, Severity, SourceSpan};

    #[test]
    fn failures_have_human_and_machine_presentations() {
        let failure = Failure::one(diagnostic(
            Failure::yckr_code(1002),
            "No view source was found.",
            Some(String::from("Add client/pages/view.html.")),
            None,
        ));
        assert!(failure.to_string().contains("error[YC1002]"));
        assert_eq!(failure.report().contract_version, 2);
        assert_eq!(failure.diagnostics().len(), 1);
    }

    #[test]
    fn multiple_diagnostics_render_spans_and_separation() {
        let failure = Failure::new(vec![
            Diagnostic {
                code: "YC1001".parse().unwrap_or_else(|_| unreachable!()),
                severity: Severity::Warning,
                message: String::from("First"),
                help: None,
                spans: vec![
                    SourceSpan::new("client/pages/tac.html", 1, 4)
                        .unwrap_or_else(|_| unreachable!()),
                ],
            },
            Diagnostic {
                code: "YC1002".parse().unwrap_or_else(|_| unreachable!()),
                severity: Severity::Information,
                message: String::from("Second"),
                help: Some(String::from("Continue.")),
                spans: Vec::new(),
            },
        ]);
        let rendered = failure.to_string();
        assert!(rendered.contains("warning[YC1001]"));
        assert!(rendered.contains("client/pages/tac.html:1..4"));
        assert!(rendered.contains("\n\ninformation[YC1002]"));
    }

    fn refused_at(file: &str, start: usize, end: usize) -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(1002),
            "Refused.",
            None,
            source_span(file, start, end),
        ))
    }

    fn project(file: &str, source: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap_or_else(|error| panic!("project: {error}"));
        std::fs::write(root.path().join(file), source)
            .unwrap_or_else(|error| panic!("file: {error}"));
        root
    }

    #[test]
    fn a_located_failure_prints_the_line_and_the_column() {
        let root = project("view.html", "<p>\n  \u{e9}{name}\n</p>\n");
        let failure = refused_at("view.html", 8, 14).located(root.path());
        assert!(
            failure.to_string().contains("  --> view.html:2:4\n"),
            "{failure}"
        );
    }

    #[test]
    fn a_located_failure_keeps_the_bytes_in_the_report() {
        let root = project("view.html", "<p>\n  {name}\n</p>\n");
        let failure = refused_at("view.html", 6, 12).located(root.path());
        let report = failure.report();
        let span = &report.diagnostics[0].spans[0];
        assert_eq!([span.start, span.end], [6, 12]);
    }

    #[test]
    fn a_place_that_cannot_be_read_prints_only_the_file() {
        let root = project("view.html", "<p>");
        for failure in [
            refused_at("missing.html", 4, 9),
            refused_at("view.html", 40, 41),
            refused_at("../outside.html", 4, 9),
        ] {
            let text = failure.located(root.path()).to_string();
            assert!(text.contains(".html\n"), "{text}");
        }
    }

    #[test]
    fn a_place_at_the_end_of_the_file_prints_the_line_and_the_column() {
        let root = project("view.html", "<p>\n</p>");
        for end in [8, 9] {
            let failure = refused_at("view.html", 8, end).located(root.path());
            assert!(
                failure.to_string().contains("  --> view.html:2:5\n"),
                "{failure}"
            );
        }
    }

    #[test]
    fn a_missing_file_has_no_line_for_its_first_character() {
        let root = project("view.html", "<p>");
        let failure = refused_at("missing.html", 0, 1).located(root.path());
        assert!(
            failure.to_string().contains("  --> missing.html\n"),
            "{failure}"
        );
    }

    #[test]
    fn a_span_of_the_whole_file_prints_only_the_file() {
        for end in [0, "view.html".len()] {
            let failure = refused_at("view.html", 0, end);
            assert!(
                failure.to_string().contains("  --> view.html\n"),
                "{failure}"
            );
        }
    }

    #[test]
    fn a_native_relative_path_becomes_a_forward_slash_span_file() {
        let native = Path::new("client")
            .join("delegates")
            .join("StepDelegate.cs");
        let span = source_span(&native.to_string_lossy(), 14, 15);
        assert_eq!(
            span.map(|span| span.file),
            Some(String::from("client/delegates/StepDelegate.cs"))
        );
    }

    #[test]
    fn an_absolute_native_path_never_becomes_a_span_file() {
        let absolute = std::env::temp_dir().join("client").join("tac.html");
        assert_eq!(source_span(&absolute.to_string_lossy(), 0, 1), None);
    }
}
