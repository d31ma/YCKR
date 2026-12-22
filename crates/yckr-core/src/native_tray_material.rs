use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum NativeTrayMaterial {
    #[default]
    Opaque,
    Popover,
}
