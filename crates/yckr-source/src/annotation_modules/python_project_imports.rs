use super::python_imports::PythonImports;
use super::python_origins::PythonOrigins;
use crate::model_sources::ModelSources;
use std::ffi::OsStr;
use std::path::Path;
use yckr_core::failure::Failure;
use yckr_core::source_mask::masked_source;

pub(super) struct PythonProjectImports;

impl PythonProjectImports {
    const EXTENSION: &'static str = "py";

    pub(super) fn check<'a>(
        root: &Path,
        entry: &Path,
        sources: impl Iterator<Item = &'a str>,
    ) -> Result<(), Failure> {
        let code: Vec<&str> = sources.filter(|_| Self::is_python(entry)).collect();
        let masked = masked_source(entry, &code.join("\n\n"))?;
        let origins = PythonOrigins::read(&masked);
        PythonImports::check_bindings(entry, origins.written())
            .or_else(|_| Self::check_with_models(root, entry, &origins))
    }

    fn is_python(entry: &Path) -> bool {
        entry.extension() == Some(OsStr::new(Self::EXTENSION))
    }

    fn check_with_models(
        root: &Path,
        entry: &Path,
        origins: &PythonOrigins<'_>,
    ) -> Result<(), Failure> {
        let masked = masked_source(entry, &Self::model_text(root, entry)?)?;
        let models = PythonOrigins::read(&masked);
        PythonImports::check_bindings(entry, origins.followed_into(&models))
    }

    fn model_text(root: &Path, entry: &Path) -> Result<String, Failure> {
        let realm = entry.iter().next().and_then(OsStr::to_str);
        let models = ModelSources::read(root, realm.unwrap_or_default(), Self::EXTENSION)?;
        let sources: Vec<String> = models
            .project_files()
            .into_iter()
            .map(|(_, source)| source)
            .collect();
        Ok(sources.join("\n\n"))
    }
}
