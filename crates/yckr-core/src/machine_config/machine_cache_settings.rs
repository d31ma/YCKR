use serde::Deserialize;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MachineCacheSettings {
    pub(super) dir: Option<PathBuf>,
    pub(super) probe_dir: Option<PathBuf>,
}
