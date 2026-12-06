use serde::Deserialize;
use std::num::NonZeroU64;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MachineHandlerSettings {
    pub(super) compile_seconds: Option<NonZeroU64>,
}
