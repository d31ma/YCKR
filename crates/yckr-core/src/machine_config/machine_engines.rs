use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct MachineEngines {
    pub(super) kwyckr: Option<PathBuf>,
    pub(super) kyckr: Option<PathBuf>,
    pub(super) byckr: Option<PathBuf>,
}

impl MachineEngines {
    pub(super) fn first_relative(&self) -> Option<(&'static str, &Path)> {
        self.entries()
            .into_iter()
            .find_map(|(name, path)| Self::relative_entry(name, path))
    }

    fn entries(&self) -> [(&'static str, Option<&Path>); 3] {
        [
            ("kwyckr", self.kwyckr.as_deref()),
            ("kyckr", self.kyckr.as_deref()),
            ("byckr", self.byckr.as_deref()),
        ]
    }

    fn relative_entry<'path>(
        name: &'static str,
        path: Option<&'path Path>,
    ) -> Option<(&'static str, &'path Path)> {
        path.filter(|path| !path.is_absolute())
            .map(|path| (name, path))
    }
}
