use super::test_profile_error::TestProfileError;
use super::test_section::TestSection;
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct ProfileFile {
    pub(crate) test: TestSection,
}

impl ProfileFile {
    pub(crate) fn read(value: Value, path: &Path) -> Result<Self, TestProfileError> {
        serde_json::from_value(value).map_err(|error| TestProfileError::invalid(path, &error))
    }
}
