use super::reached_utility::ReachedUtility;
use super::{Failure, Module, read_module_text};
use crate::annotation_layout::UtilityLayout;
use cap_std::fs::Dir;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) struct ReachedUtilities {
    reached: BTreeSet<PathBuf>,
}

impl ReachedUtilities {
    pub(super) fn read(
        root: &Dir,
        entry: &Path,
        entry_source: &str,
        paths: &[PathBuf],
    ) -> Result<Self, Failure> {
        let utilities = Self::utilities(root, paths)?;
        let mut words = Self::words(entry, entry_source);
        Self::add_role_words(root, paths, &mut words)?;
        let reached = Self::walk(&utilities, words);
        Ok(Self { reached })
    }

    pub(super) fn holds(&self, path: &Path) -> bool {
        Self::kept(&self.reached, path)
    }

    fn kept(reached: &BTreeSet<PathBuf>, path: &Path) -> bool {
        if UtilityLayout::is_utility(path) {
            return reached.contains(path);
        }
        true
    }

    fn utilities(root: &Dir, paths: &[PathBuf]) -> Result<Vec<ReachedUtility>, Failure> {
        paths
            .iter()
            .filter(|path| UtilityLayout::is_utility(path))
            .map(|path| Self::utility(root, path))
            .collect()
    }

    fn utility(root: &Dir, path: &Path) -> Result<ReachedUtility, Failure> {
        let source = read_module_text(root, path, Module::MAX_SOURCE)?;
        let names = crate::annotation_layout::declaration_names(path, &source)?;
        Ok(ReachedUtility {
            path: path.to_path_buf(),
            names,
            source,
        })
    }

    fn add_role_words(
        root: &Dir,
        paths: &[PathBuf],
        words: &mut BTreeSet<String>,
    ) -> Result<(), Failure> {
        for path in paths.iter().filter(|path| !UtilityLayout::is_utility(path)) {
            let source = read_module_text(root, path, Module::MAX_SOURCE)?;
            words.extend(Self::words(path, &source));
        }
        Ok(())
    }

    fn walk(utilities: &[ReachedUtility], mut words: BTreeSet<String>) -> BTreeSet<PathBuf> {
        let mut reached = BTreeSet::new();
        while let Some(found) = Self::next_reached(utilities, &words, &reached) {
            words.extend(Self::words(&found.path, &found.source));
            reached.insert(found.path.clone());
        }
        reached
    }

    fn next_reached<'a>(
        utilities: &'a [ReachedUtility],
        words: &BTreeSet<String>,
        reached: &BTreeSet<PathBuf>,
    ) -> Option<&'a ReachedUtility> {
        utilities
            .iter()
            .filter(|utility| !reached.contains(&utility.path))
            .find(|utility| Self::named(utility, words))
    }

    fn named(utility: &ReachedUtility, words: &BTreeSet<String>) -> bool {
        utility.names.iter().any(|name| words.contains(name))
    }

    fn words(path: &Path, source: &str) -> BTreeSet<String> {
        let code = crate::annotation_layout::masked_source(path, source)
            .unwrap_or_else(|_| source.to_string());
        code.split(|value: char| !Self::word_character(value))
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect()
    }

    fn word_character(value: char) -> bool {
        value.is_ascii_alphanumeric() || value == '_' || value == '$'
    }
}
