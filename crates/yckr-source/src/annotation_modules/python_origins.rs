use super::python_import::PythonImport;
use std::collections::BTreeSet;

pub(super) struct PythonOrigins<'a> {
    code: &'a str,
    bindings: Vec<(String, String)>,
}

impl<'a> PythonOrigins<'a> {
    const MODEL: &'static str = "models.";
    const EVERY_NAME: &'static str = "*";
    const DECLARATIONS: [&'static str; 3] = ["class ", "def ", "type "];

    pub(super) fn read(code: &'a str) -> Self {
        let bindings = PythonImport::read_all(code)
            .iter()
            .filter(|import| import.at_file_level)
            .flat_map(PythonImport::bindings)
            .filter(|(name, _)| name != Self::EVERY_NAME)
            .collect();
        Self { code, bindings }
    }

    pub(super) fn resolved(&self) -> Vec<(String, String)> {
        self.bindings
            .iter()
            .filter_map(|(name, origin)| Some((name.clone(), self.origin(origin)?)))
            .collect()
    }

    pub(super) fn written(&self) -> Vec<(String, String)> {
        self.bindings.clone()
    }

    pub(super) fn followed_into(&self, models: &PythonOrigins<'_>) -> Vec<(String, String)> {
        self.bindings
            .iter()
            .map(|(name, origin)| (name.clone(), models.first_import(origin)))
            .collect()
    }

    fn first_import(&self, origin: &str) -> String {
        origin
            .strip_prefix(Self::MODEL)
            .filter(|name| !self.declares(name))
            .and_then(|name| self.only_import(name))
            .unwrap_or_else(|| origin.to_owned())
    }

    fn only_import(&self, name: &str) -> Option<String> {
        let origins: BTreeSet<&String> = self
            .bindings
            .iter()
            .filter(|(bound, origin)| bound == name && !origin.starts_with(Self::MODEL))
            .map(|(_, origin)| origin)
            .collect();
        origins
            .first()
            .filter(|_| origins.len() == 1)
            .map(|origin| (*origin).clone())
    }

    fn origin(&self, origin: &str) -> Option<String> {
        origin
            .strip_prefix(Self::MODEL)
            .filter(|name| !self.declares(name))
            .map_or_else(|| Some(origin.to_owned()), |name| self.passed_on(name))
    }

    fn passed_on(&self, name: &str) -> Option<String> {
        self.bindings
            .iter()
            .find(|(bound, origin)| bound == name && !origin.starts_with(Self::MODEL))
            .map(|(_, origin)| origin.clone())
    }

    fn declares(&self, name: &str) -> bool {
        self.code.lines().any(|line| Self::declared(line) == name)
    }

    fn declared(line: &str) -> &str {
        let written = Self::DECLARATIONS
            .iter()
            .find_map(|word| line.strip_prefix(word))
            .unwrap_or(line);
        written
            .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
            .next()
            .unwrap_or_default()
    }
}
