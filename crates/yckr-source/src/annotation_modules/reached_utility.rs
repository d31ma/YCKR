use std::path::PathBuf;

pub(super) struct ReachedUtility {
    pub(super) path: PathBuf,
    pub(super) names: Vec<String>,
    pub(super) source: String,
}
