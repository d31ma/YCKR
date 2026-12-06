use super::RoleFiles;
use crate::Failure;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use yckr_core::failure::diagnostic;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RecordedCalls {
    realms: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    languages: BTreeMap<String, BTreeMap<String, bool>>,
    #[serde(default)]
    successful: bool,
    #[serde(default)]
    results: BTreeMap<String, bool>,
    #[serde(default)]
    version: u8,
}

impl Default for RecordedCalls {
    fn default() -> Self {
        Self {
            realms: BTreeMap::new(),
            languages: BTreeMap::new(),
            successful: false,
            results: BTreeMap::new(),
            version: Self::VERSION,
        }
    }
}

impl RecordedCalls {
    const FOLDER: [&'static str; 2] = [".tachyon", "coverage"];
    const FILE_NAME: &'static str = "calls.json";
    const LOCK_FILE_NAME: &'static str = "calls.lock";
    const TEMPORARY_EXTENSION: &'static str = "json.partial";
    const WRITE_FAILURE: u16 = 2024;
    const ONE_FLAG_VERSION: u8 = 0;
    const VERSION: u8 = 2;

    pub fn add(&mut self, realm: &str, case: &str, called: &[String]) {
        let calls = self.realms.entry(realm.to_owned()).or_default();
        Self::keep_each(calls, called, case);
    }

    pub fn add_unit(&mut self, realm: &str, language: &str, ran: bool) {
        let languages = self.languages.entry(realm.to_owned()).or_default();
        let any_ran = languages.entry(language.to_owned()).or_default();
        *any_ran |= ran;
    }

    pub fn set_successful(&mut self, successful: bool) {
        self.successful = successful;
        for realm in self.held_realms() {
            self.results.insert(realm, successful);
        }
    }

    pub fn set_realm_successful(&mut self, realm: &str, successful: bool) {
        self.results.insert(realm.to_owned(), successful);
        self.successful = self.every_held_realm_passed();
    }

    pub fn invalidate(project: &Path) -> Result<(), Failure> {
        let _lock = Self::lock(project)?;
        let mut calls = Self::read(project).unwrap_or_default();
        calls.set_successful(false);
        calls.write_while_locked(project)
    }

    pub fn invalidate_realm(project: &Path, realm: &str) -> Result<(), Failure> {
        let _lock = Self::lock(project)?;
        let mut calls = Self::read(project).unwrap_or_default();
        calls.set_realm_successful(realm, false);
        calls.write_while_locked(project)
    }

    pub fn write_realm(&self, project: &Path, realm: &str) -> Result<(), Failure> {
        let _lock = Self::lock(project)?;
        let mut calls = Self::read(project).unwrap_or_default();
        calls.replace_realm(self, realm);
        calls.write_while_locked(project)
    }

    #[must_use]
    pub fn realm_successful(&self, realm: &str) -> bool {
        self.results.get(realm).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn could_not_run(&self, realm: &str, language: &str) -> bool {
        self.languages
            .get(realm)
            .and_then(|languages| languages.get(language))
            .is_some_and(|ran| !ran)
    }

    #[must_use]
    pub fn first_case(&self, realm: &str, key: &str) -> Option<&str> {
        self.realms
            .get(realm)
            .and_then(|calls| calls.get(key))
            .map(String::as_str)
    }

    #[must_use]
    pub fn read(project: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(Self::path(project)).ok()?;
        let calls: Self = serde_json::from_str(&text).ok()?;
        Some(calls.with_realm_results())
    }

    #[must_use]
    pub fn read_current(project: &Path) -> Option<Self> {
        let recorded = Self::recorded_time(project)?;
        let changed = RoleFiles::newest_change(project);
        Self::read(project)
            .filter(|calls| calls.passed_for(project))
            .filter(|_| changed.is_none_or(|changed| changed <= recorded))
    }

    pub fn write(&self, project: &Path) -> Result<(), Failure> {
        let _lock = Self::lock(project)?;
        self.write_while_locked(project)
    }

    #[must_use]
    pub fn path(project: &Path) -> PathBuf {
        Self::folder(project).join(Self::FILE_NAME)
    }

    #[must_use]
    pub fn lock_path(project: &Path) -> PathBuf {
        Self::folder(project).join(Self::LOCK_FILE_NAME)
    }

    fn folder(project: &Path) -> PathBuf {
        let folder: PathBuf = Self::FOLDER.iter().collect();
        project.join(folder)
    }

    fn write_while_locked(&self, project: &Path) -> Result<(), Failure> {
        let path = Self::path(project);
        let text = serde_json::to_string_pretty(&self.in_current_version()).unwrap_or_default();
        Self::write_text(&path, &text).map_err(|error| Self::write_failure(&path, &error))
    }

    fn lock(project: &Path) -> Result<File, Failure> {
        let path = Self::lock_path(project);
        Self::open_locked(&path).map_err(|error| Self::write_failure(&path, &error))
    }

    fn open_locked(path: &Path) -> std::io::Result<File> {
        std::fs::create_dir_all(path.parent().unwrap_or(path))?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        file.lock()?;
        Ok(file)
    }

    fn held_realms(&self) -> BTreeSet<String> {
        let mut held: BTreeSet<String> = self.realms.keys().cloned().collect();
        held.extend(self.languages.keys().cloned());
        held.extend(self.results.keys().cloned());
        held
    }

    fn every_held_realm_passed(&self) -> bool {
        self.held_realms()
            .iter()
            .all(|realm| self.realm_successful(realm))
    }

    fn holds_every_realm_in_use(&self, project: &Path) -> bool {
        let held = self.held_realms();
        RoleFiles::realms_in_use(project)
            .into_iter()
            .all(|realm| held.contains(realm))
    }

    fn passed_for(&self, project: &Path) -> bool {
        if self.version == Self::ONE_FLAG_VERSION {
            return self.successful;
        }
        self.passed_in_every_realm(project)
    }

    fn passed_in_every_realm(&self, project: &Path) -> bool {
        let passed = self.every_held_realm_passed();
        let complete = self.holds_every_realm_in_use(project);
        passed && complete
    }

    fn with_realm_results(mut self) -> Self {
        if self.version == Self::ONE_FLAG_VERSION {
            self.set_successful(self.successful);
        }
        self
    }

    fn in_current_version(&self) -> Self {
        let mut calls = self.clone();
        calls.version = Self::VERSION;
        calls
    }

    fn replace_realm(&mut self, other: &Self, realm: &str) {
        Self::replace_entry(&mut self.realms, &other.realms, realm);
        Self::replace_entry(&mut self.languages, &other.languages, realm);
        self.set_realm_successful(realm, other.realm_successful(realm));
    }

    fn replace_entry<T: Clone>(
        target: &mut BTreeMap<String, T>,
        source: &BTreeMap<String, T>,
        realm: &str,
    ) {
        target.remove(realm);
        let entry = source.get(realm).cloned();
        target.extend(entry.map(|value| (realm.to_owned(), value)));
    }

    fn recorded_time(project: &Path) -> Option<SystemTime> {
        std::fs::metadata(Self::path(project))
            .and_then(|metadata| metadata.modified())
            .ok()
    }

    fn keep_each(calls: &mut BTreeMap<String, String>, called: &[String], case: &str) {
        for key in called {
            Self::keep_first(calls, key, case);
        }
    }

    fn keep_first(calls: &mut BTreeMap<String, String>, key: &str, case: &str) {
        calls
            .entry(key.to_owned())
            .or_insert_with(|| case.to_owned());
    }

    fn write_text(path: &Path, text: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(path.parent().unwrap_or(path))?;
        let partial = Self::partial_path(path);
        std::fs::write(&partial, text)?;
        std::fs::rename(&partial, path).inspect_err(|_| Self::remove_partial(&partial))
    }

    fn partial_path(path: &Path) -> PathBuf {
        let extension = format!("{}.{}", std::process::id(), Self::TEMPORARY_EXTENSION);
        path.with_extension(extension)
    }

    fn remove_partial(partial: &Path) {
        let _removed = std::fs::remove_file(partial);
    }

    fn write_failure(path: &Path, error: &std::io::Error) -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(Self::WRITE_FAILURE),
            format!(
                "Cannot write the recorded test calls to {}: {error}",
                path.display()
            ),
            Some(String::from(
                "Keep .tachyon/coverage a regular directory inside the project that yckr can write.",
            )),
            None,
        ))
    }
}
