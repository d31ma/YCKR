use super::cohesion_section::CohesionSection;
use super::project_folders::ProjectFolders;
use super::require_section::RequireSection;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct TestSection {
    pub(crate) ci: bool,
    pub(crate) time_scale: f64,
    pub(crate) require: RequireSection,
    pub(crate) cohesion: CohesionSection,
    pub(crate) design: ProjectFolders,
    pub(crate) duplication: ProjectFolders,
}

impl TestSection {
    const DEFAULT_TIME_SCALE: f64 = 1.0;
}

impl Default for TestSection {
    fn default() -> Self {
        Self {
            ci: false,
            time_scale: Self::DEFAULT_TIME_SCALE,
            require: RequireSection::default(),
            cohesion: CohesionSection::default(),
            design: ProjectFolders::default(),
            duplication: ProjectFolders::default(),
        }
    }
}
