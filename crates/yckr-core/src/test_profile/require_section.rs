use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RequireSection {
    toolchains: BTreeMap<String, bool>,
}

impl RequireSection {
    pub(crate) fn toolchains_required(&self, area: &str) -> bool {
        self.toolchains.get(area).copied().unwrap_or_default()
    }
}
