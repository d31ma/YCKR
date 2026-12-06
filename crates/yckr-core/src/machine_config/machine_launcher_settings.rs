use serde::Deserialize;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MachineLauncherSettings {
    pub(super) release_base: Option<String>,
    pub(super) engine_cache_dir: Option<PathBuf>,
}
