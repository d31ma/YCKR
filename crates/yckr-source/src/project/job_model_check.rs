use crate::handler_declaration::lowercase_extension;
use std::path::Path;
use yckr_core::failure::{Failure, diagnostic, source_span};
use yckr_core::lua_types::LuaTypes;
use yckr_core::route_types::{ModelTable, Shape, TypeText};
use yckr_diagnostics::Diagnostic;

pub(super) struct JobModelCheck;

impl JobModelCheck {
    const CODE: u16 = 2015;
    const RUBY: &'static str = "rb";
    const LUA: &'static str = "lua";
    const HELP: &'static str = "The input of a job is one model from server/models/, written in the language of the job worker. Add the model there, or fix the type in the comment above POST.";

    pub(super) fn refusal(root: &Path, relative: &str, input: Option<&str>) -> Option<Diagnostic> {
        let language = lowercase_extension(Path::new(relative));
        let shape = input.and_then(|written| Self::shape(&language, written))?;
        let models = ModelTable::read(root, &language).ok()?;
        models
            .check_names(&shape)
            .err()
            .map(|message| Self::unknown(relative, &message))
    }

    fn shape(language: &str, written: &str) -> Option<Shape> {
        let documented = match language {
            Self::RUBY => written.to_owned(),
            Self::LUA => LuaTypes::yard(written),
            _ => return None,
        };
        TypeText::shape(Self::RUBY, &documented).ok()
    }

    fn unknown(relative: &str, message: &str) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(Self::CODE),
            format!("Cannot read the type of the job input in '{relative}': {message}"),
            Some(String::from(Self::HELP)),
            source_span(relative, 0, relative.len()),
        )
    }
}
