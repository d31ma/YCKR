use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct ProjectFolders {
    pub(crate) roots: Vec<String>,
}
