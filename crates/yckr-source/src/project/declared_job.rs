use crate::handler_declaration::DeclaredHandler;
use crate::job::Job;
use std::path::Path;
use std::sync::Arc;
use yckr_core::route_types::{ModelTable, Shape};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeclaredJob {
    pub(super) relative: String,
    pub(super) job: Job,
    pub(super) source: Arc<DeclaredHandler>,
    pub(super) input: Option<String>,
    pub(super) input_shape: Option<Shape>,
    pub(super) input_models: Arc<ModelTable>,
}

impl DeclaredJob {
    pub fn relative(&self) -> &str {
        &self.relative
    }

    pub fn name(&self) -> &str {
        Self::name_of(&self.relative)
    }

    pub const fn job(&self) -> &Job {
        &self.job
    }

    pub const fn source(&self) -> &Arc<DeclaredHandler> {
        &self.source
    }

    pub fn input(&self) -> Option<&str> {
        self.input.as_deref()
    }

    pub const fn input_shape(&self) -> Option<&Shape> {
        self.input_shape.as_ref()
    }

    pub fn input_models(&self) -> &ModelTable {
        &self.input_models
    }

    pub(super) fn name_of(relative: &str) -> &str {
        Path::new(relative)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(relative)
    }
}
