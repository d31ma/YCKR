use serde::Deserialize;

#[derive(Deserialize)]
#[serde(default)]
pub(crate) struct CohesionSection {
    pub(crate) files: Vec<String>,
    pub(crate) root: String,
}

impl CohesionSection {
    const CURRENT_FOLDER: &'static str = ".";
}

impl Default for CohesionSection {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            root: String::from(Self::CURRENT_FOLDER),
        }
    }
}
