use super::profile_file::ProfileFile;
use super::test_profile_error::TestProfileError;
use serde_json::Value;
use std::io::ErrorKind;
use std::path::Path;

pub(crate) struct ProfileLayer;

impl ProfileLayer {
    const EMPTY_OBJECT: &'static str = "{}";
    const NOT_AN_OBJECT: &'static str = "the file must hold one JSON object";

    pub(crate) fn read(path: &Path) -> Result<Value, TestProfileError> {
        let text = Self::optional_text(path)?;
        let value: Value =
            serde_json::from_str(&text).map_err(|error| TestProfileError::invalid(path, &error))?;
        let object = Self::object(value, path)?;
        ProfileFile::read(object.clone(), path)?;
        Ok(object)
    }

    fn optional_text(path: &Path) -> Result<String, TestProfileError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(text),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                Ok(String::from(Self::EMPTY_OBJECT))
            }
            Err(error) => Err(TestProfileError::unreadable(path, &error)),
        }
    }

    fn object(value: Value, path: &Path) -> Result<Value, TestProfileError> {
        match value {
            Value::Object(_) => Ok(value),
            _ => Err(TestProfileError::invalid(path, &Self::NOT_AN_OBJECT)),
        }
    }
}
