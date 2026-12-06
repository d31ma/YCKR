use std::fmt::{Display, Formatter};
use std::path::Path;

#[derive(Debug)]
pub struct TestProfileError {
    message: String,
}

impl TestProfileError {
    pub(crate) fn unreadable(path: &Path, error: &std::io::Error) -> Self {
        Self {
            message: format!("cannot read the test profile {}: {error}", path.display()),
        }
    }

    pub(crate) fn invalid(path: &Path, error: &dyn Display) -> Self {
        Self {
            message: format!("the test profile {} is not valid: {error}", path.display()),
        }
    }

    pub(crate) fn no_root(start: &Path, marker: &str) -> Self {
        Self {
            message: format!(
                "no folder at or above {} holds {marker} or a Cargo.toml with [workspace]",
                start.display()
            ),
        }
    }
}

impl Display for TestProfileError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for TestProfileError {}
