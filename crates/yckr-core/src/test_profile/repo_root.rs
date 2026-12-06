use super::test_profile_error::TestProfileError;
use std::path::{Path, PathBuf};

pub(crate) struct RepoRoot;

impl RepoRoot {
    const CARGO_FILE: &'static str = "Cargo.toml";
    const WORKSPACE_TABLE: &'static str = "[workspace]";

    pub(crate) fn find(start: &Path, marker: &str) -> Result<PathBuf, TestProfileError> {
        Self::first_root(start, marker)
            .map(Path::to_path_buf)
            .ok_or_else(|| TestProfileError::no_root(start, marker))
    }

    fn first_root<'a>(start: &'a Path, marker: &str) -> Option<&'a Path> {
        start
            .ancestors()
            .find(|folder| Self::is_root(folder, marker))
    }

    fn is_root(folder: &Path, marker: &str) -> bool {
        folder.join(marker).is_file() || Self::is_workspace(folder)
    }

    fn is_workspace(folder: &Path) -> bool {
        std::fs::read_to_string(folder.join(Self::CARGO_FILE))
            .is_ok_and(|text| text.contains(Self::WORKSPACE_TABLE))
    }
}
