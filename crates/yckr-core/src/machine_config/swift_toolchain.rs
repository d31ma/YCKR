use serde::Deserialize;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SwiftToolchain {
    pub(super) wasm_compiler: Option<PathBuf>,
    pub(super) wasm_sdk: Option<PathBuf>,
}
