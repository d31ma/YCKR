use super::name_refusal::NameRefusal;
use super::{ApplicationConfig, Environment, Failure, bounded_value, invalid, read_bytes};
use cap_std::fs::Dir;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub(super) struct Secrets {
    file: BTreeMap<String, String>,
}

impl Secrets {
    pub(super) const OPEN: &'static str = "${";
    const CLOSE: &'static str = "}";
    const FILE: &'static str = ".env";
    const NAMESPACE_DEPTH: usize = 1;
    const PROPERTY_SEPARATOR: &'static str = ".";

    pub(super) fn open(directory: &Dir) -> Result<Self, Failure> {
        let file = Self::read_file(directory)?;
        Ok(Self { file })
    }

    pub(super) fn resolve(
        &self,
        document: &mut Value,
        environment: &Environment<'_>,
    ) -> Result<(), Failure> {
        let mut path = Vec::new();
        self.resolve_value(document, environment, &mut path)
    }

    pub(super) fn placeholder_name(text: &str) -> Option<&str> {
        text.strip_prefix(Self::OPEN)?.strip_suffix(Self::CLOSE)
    }

    fn resolve_value(
        &self,
        value: &mut Value,
        environment: &Environment<'_>,
        path: &mut Vec<String>,
    ) -> Result<(), Failure> {
        match value {
            Value::Object(members) => self.resolve_members(members, environment, path),
            Value::Array(items) => self.resolve_items(items, environment, path),
            Value::String(text) => self.resolve_text(text, environment, path),
            _ => Ok(()),
        }
    }

    fn resolve_members(
        &self,
        members: &mut Map<String, Value>,
        environment: &Environment<'_>,
        path: &mut Vec<String>,
    ) -> Result<(), Failure> {
        for (key, member) in members.iter_mut() {
            path.push(key.clone());
            self.resolve_value(member, environment, path)?;
            path.pop();
        }
        Ok(())
    }

    fn resolve_items(
        &self,
        items: &mut [Value],
        environment: &Environment<'_>,
        path: &mut Vec<String>,
    ) -> Result<(), Failure> {
        for item in items {
            self.resolve_value(item, environment, path)?;
        }
        Ok(())
    }

    fn resolve_text(
        &self,
        text: &mut String,
        environment: &Environment<'_>,
        path: &[String],
    ) -> Result<(), Failure> {
        let Some(name) = Self::placeholder_name(text) else {
            return Ok(());
        };
        let secret = self
            .lookup(name, environment)?
            .ok_or_else(|| invalid(Self::missing(name, path)))?;
        *text = bounded_value(secret)?;
        Ok(())
    }

    fn lookup(&self, name: &str, environment: &Environment<'_>) -> Result<Option<String>, Failure> {
        let from_process = environment(name)?;
        Ok(from_process.or_else(|| self.file.get(name).cloned()))
    }

    fn missing(name: &str, path: &[String]) -> String {
        let property = path
            .get(Self::NAMESPACE_DEPTH..)
            .unwrap_or_default()
            .join(Self::PROPERTY_SEPARATOR);
        format!(
            "The secret {name}, named by the property {property}, is not set in the process environment or in project-root .env."
        )
    }

    fn read_file(directory: &Dir) -> Result<BTreeMap<String, String>, Failure> {
        let Some(bytes) = read_bytes(directory, Self::FILE, false)? else {
            return Ok(BTreeMap::new());
        };
        let source =
            std::str::from_utf8(&bytes).map_err(|_| invalid("Project-root .env must be UTF-8."))?;
        let mut entries = BTreeMap::new();
        for line in source.lines() {
            Self::read_line(line.trim(), &mut entries)?;
        }
        Ok(entries)
    }

    fn read_line(line: &str, entries: &mut BTreeMap<String, String>) -> Result<(), Failure> {
        if line.is_empty() || line.starts_with('#') {
            return Ok(());
        }
        let (name, raw_value) = line.split_once('=').ok_or_else(|| {
            invalid(
                "Each .env entry must be NAME=value; shell commands and export statements are not supported.",
            )
        })?;
        let name = Self::checked_name(name.trim())?;
        let value = Self::unquote_value(raw_value.trim())?;
        Self::insert(entries, name, value)
    }

    fn checked_name(name: &str) -> Result<&str, Failure> {
        NameRefusal::of(name).map_or(Ok(name), |refusal| Err(invalid(refusal.message())))
    }

    fn insert(
        entries: &mut BTreeMap<String, String>,
        name: &str,
        value: String,
    ) -> Result<(), Failure> {
        let fresh = entries.insert(name.to_owned(), value).is_none();
        if fresh && entries.len() <= ApplicationConfig::MAX_KEYS {
            return Ok(());
        }
        Err(invalid(
            "Project-root .env has duplicate names or more than 128 entries.",
        ))
    }

    fn unquote_value(raw_value: &str) -> Result<String, Failure> {
        if !raw_value.starts_with(['\'', '"']) {
            return bounded_value(raw_value.to_owned());
        }
        let bytes = raw_value.as_bytes();
        if bytes.len() < 2 || bytes.first() != bytes.last() {
            return Err(invalid(
                "Quoted .env values must end with the same quote on one line.",
            ));
        }
        bounded_value(raw_value[1..raw_value.len() - 1].to_owned())
    }
}
