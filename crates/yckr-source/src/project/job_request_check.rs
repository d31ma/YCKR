use crate::handler_declaration::lowercase_extension;
use std::path::Path;
use yckr_core::failure::{Failure, diagnostic, source_span};
use yckr_core::route_types::ModelTable;
use yckr_diagnostics::Diagnostic;

pub(super) struct JobRequestCheck;

impl JobRequestCheck {
    const CODE: u16 = 1504;
    const HELP: &'static str =
        "Name that parameter `request`, or give POST a model from server/models/ as the job input.";

    pub(super) fn refusal(root: &Path, relative: &str, input: Option<&str>) -> Option<Diagnostic> {
        let language = lowercase_extension(Path::new(relative));
        let kind = Self::request_type(&language)?;
        let models = ModelTable::read(root, &language).ok()?;
        input
            .filter(|written| Self::type_name(written) == kind)
            .filter(|_| !models.contains(kind))
            .map(|_| Self::renamed(relative, kind))
    }

    fn request_type(language: &str) -> Option<&'static str> {
        match language {
            "java" | "groovy" | "kt" => Some("HttpExchange"),
            "cs" | "fs" => Some("HttpRequestMessage"),
            "js" | "ts" | "py" | "dart" | "rs" | "go" => Some("Request"),
            _ => None,
        }
    }

    fn type_name(written: &str) -> &str {
        let (plain, _) = written.split_once('<').unwrap_or((written, ""));
        plain
            .rsplit(|character: char| !character.is_alphanumeric() && character != '_')
            .find(|word| !word.is_empty())
            .unwrap_or_default()
    }

    fn renamed(relative: &str, kind: &str) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(Self::CODE),
            format!(
                "Job worker '{relative}' takes the request, a {kind}, under another name than `request`, so it would count as the job input"
            ),
            Some(String::from(Self::HELP)),
            source_span(relative, 0, relative.len()),
        )
    }
}
