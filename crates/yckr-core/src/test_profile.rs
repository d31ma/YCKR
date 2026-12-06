mod cohesion_section;
mod continuous_integration;
mod json_merge;
mod profile_file;
mod profile_layer;
mod project_folders;
mod repo_root;
mod require_section;
mod test_profile_error;
mod test_section;
#[cfg(test)]
mod tests;

pub use test_profile_error::TestProfileError;

use continuous_integration::ContinuousIntegration;
use json_merge::JsonMerge;
use profile_file::ProfileFile;
use profile_layer::ProfileLayer;
use repo_root::RepoRoot;
use std::path::Path;
use test_section::TestSection;

pub struct TestProfile {
    settings: TestSection,
    ci_variable: bool,
}

impl TestProfile {
    const BASE_FILE: &'static str = "application.test.json";
    const LOCAL_FILE: &'static str = "application.test.local.json";

    pub fn load(start: &Path) -> Result<Self, TestProfileError> {
        let root = RepoRoot::find(start, Self::BASE_FILE)?;
        Self::load_from(&root)
    }

    pub fn load_from(root: &Path) -> Result<Self, TestProfileError> {
        let base = ProfileLayer::read(&root.join(Self::BASE_FILE))?;
        let local = ProfileLayer::read(&root.join(Self::LOCAL_FILE))?;
        let merged = ProfileFile::read(JsonMerge::merged(base, local), root)?;
        Ok(Self {
            settings: merged.test,
            ci_variable: ContinuousIntegration::is_set(),
        })
    }

    pub fn require_toolchains(&self, area: &str) -> bool {
        self.settings.require.toolchains_required(area)
    }

    pub fn time_scale(&self) -> f64 {
        self.settings.time_scale
    }

    pub fn is_ci(&self) -> bool {
        self.ci_requested()
    }

    pub fn cohesion_files(&self) -> &[String] {
        &self.settings.cohesion.files
    }

    pub fn cohesion_root(&self) -> &str {
        &self.settings.cohesion.root
    }

    pub fn design_roots(&self) -> &[String] {
        &self.settings.design.roots
    }

    pub fn duplication_roots(&self) -> &[String] {
        &self.settings.duplication.roots
    }

    fn ci_requested(&self) -> bool {
        self.settings.ci || self.ci_variable
    }
}
