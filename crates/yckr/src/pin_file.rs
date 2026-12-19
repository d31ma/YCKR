use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::computer_pin::ComputerPin;
use crate::engine_version::EngineVersion;

pub struct PinFile {
    pub path: PathBuf,
    engines: BTreeMap<String, String>,
    checksums: BTreeMap<String, String>,
}

pub struct PinSearch {
    pub file: Option<PathBuf>,
    pub looked_in: Vec<PathBuf>,
}

impl PinSearch {
    pub const fn nowhere() -> Self {
        Self {
            file: None,
            looked_in: Vec::new(),
        }
    }
}

impl PinFile {
    pub const FILE_NAME: &'static str = "yckr.lock";
    const FORMAT_KEY: &'static str = "format";
    const FORMAT: &'static str = "1";
    const ENGINES: &'static str = "engines";
    const CHECKSUM_PREFIX: &'static str = "sha256.";
    const PROJECT_ROOT_MARK: &'static str = ".git";
    const SHA256_LENGTH: usize = 64;

    pub fn search(start: &Path) -> PinSearch {
        let mut looked_in = Vec::new();
        for folder in start.ancestors() {
            looked_in.push(folder.to_path_buf());
            let candidate = folder.join(Self::FILE_NAME);
            if candidate.is_file() {
                return PinSearch {
                    file: Some(candidate),
                    looked_in,
                };
            }
            if folder.join(Self::PROJECT_ROOT_MARK).exists() {
                break;
            }
        }
        PinSearch {
            file: None,
            looked_in,
        }
    }

    pub fn read(path: &Path, flags: &[&str]) -> Result<Self, String> {
        let text =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::parse(path, &text, flags)
    }

    pub fn version_for(&self, flag: &str) -> Option<&str> {
        self.engines.get(flag).map(String::as_str)
    }

    pub fn checksum_for(&self, flag: &str, platform: &str) -> Option<&str> {
        self.checksums
            .get(&format!("{flag}/{platform}"))
            .map(String::as_str)
    }

    fn parse(path: &Path, text: &str, flags: &[&str]) -> Result<Self, String> {
        let mut pin = Self {
            path: path.to_path_buf(),
            engines: BTreeMap::new(),
            checksums: BTreeMap::new(),
        };
        let mut reader = PinReader::new(flags);
        for (index, raw) in text.lines().enumerate() {
            reader
                .line(&mut pin, raw.trim())
                .map_err(|problem| format!("{}:{}: {problem}", path.display(), index + 1))?;
        }
        if !reader.saw_format {
            return Err(format!(
                "{}: the file must start with format = \"{}\"",
                path.display(),
                Self::FORMAT
            ));
        }
        Ok(pin)
    }
}

struct PinReader<'a> {
    flags: &'a [&'a str],
    section: Option<String>,
    sections_seen: Vec<String>,
    saw_format: bool,
}

impl<'a> PinReader<'a> {
    fn new(flags: &'a [&'a str]) -> Self {
        Self {
            flags,
            section: None,
            sections_seen: Vec::new(),
            saw_format: false,
        }
    }

    fn line(&mut self, pin: &mut PinFile, line: &str) -> Result<(), String> {
        if line.is_empty() || line.starts_with('#') {
            return Ok(());
        }
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            return self.open_section(name);
        }
        let (key, value) = Self::setting(line)?;
        self.store(pin, key, value)
    }

    fn open_section(&mut self, name: &str) -> Result<(), String> {
        if !self.saw_format {
            return Err(format!(
                "the first setting must be format = \"{}\"",
                PinFile::FORMAT
            ));
        }
        if !self.is_known_section(name) {
            return Err(Self::unknown_section(name));
        }
        if self.sections_seen.iter().any(|seen| seen == name) {
            return Err(format!("section [{name}] appears twice"));
        }
        self.sections_seen.push(name.to_owned());
        self.section = Some(name.to_owned());
        Ok(())
    }

    fn is_known_section(&self, name: &str) -> bool {
        let checksum_flag = name.strip_prefix(PinFile::CHECKSUM_PREFIX);
        name == PinFile::ENGINES || checksum_flag.is_some_and(|flag| self.flags.contains(&flag))
    }

    fn unknown_section(name: &str) -> String {
        let checksum_flag = name.strip_prefix(PinFile::CHECKSUM_PREFIX);
        if checksum_flag.is_some_and(ComputerPin::owns) {
            return ComputerPin::project_refusal();
        }
        format!("unknown section [{name}]; use [engines] or [sha256.<product flag>]")
    }

    fn unknown_product(&self, key: &str) -> String {
        if ComputerPin::owns(key) {
            return ComputerPin::project_refusal();
        }
        format!(
            "unknown product \"{key}\" in [engines]; use one of: {}",
            self.flags.join(", ")
        )
    }

    fn setting(line: &str) -> Result<(&str, &str), String> {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("expected key = \"value\", found: {line}"))?;
        let key = key.trim();
        let quoted = value.trim();
        let value = quoted
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .filter(|inner| !inner.contains(['"', '\\']))
            .ok_or_else(|| format!("the value of {key} must be one \"quoted\" string"))?;
        if key.is_empty()
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err(format!("\"{key}\" is not a valid key"));
        }
        Ok((key, value))
    }

    fn store(&mut self, pin: &mut PinFile, key: &str, value: &str) -> Result<(), String> {
        match self.section.clone() {
            None => self.store_format(key, value),
            Some(section) if section == PinFile::ENGINES => self.store_engine(pin, key, value),
            Some(section) => Self::store_checksum(pin, &section, key, value),
        }
    }

    fn store_format(&mut self, key: &str, value: &str) -> Result<(), String> {
        if key != PinFile::FORMAT_KEY || value != PinFile::FORMAT || self.saw_format {
            return Err(format!(
                "the only setting before a section is format = \"{}\"",
                PinFile::FORMAT
            ));
        }
        self.saw_format = true;
        Ok(())
    }

    fn store_engine(&self, pin: &mut PinFile, key: &str, value: &str) -> Result<(), String> {
        if !self.flags.contains(&key) {
            return Err(self.unknown_product(key));
        }
        let version = EngineVersion::normalize(value)?;
        Self::insert_once(&mut pin.engines, key.to_owned(), version, key)
    }

    fn store_checksum(
        pin: &mut PinFile,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<(), String> {
        let is_hex = value.len() == PinFile::SHA256_LENGTH
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if !is_hex {
            return Err(format!(
                "the SHA-256 for {key} must be 64 lowercase hex digits"
            ));
        }
        let flag = section.trim_start_matches(PinFile::CHECKSUM_PREFIX);
        Self::insert_once(
            &mut pin.checksums,
            format!("{flag}/{key}"),
            value.to_owned(),
            key,
        )
    }

    fn insert_once(
        map: &mut BTreeMap<String, String>,
        key: String,
        value: String,
        shown: &str,
    ) -> Result<(), String> {
        if map.insert(key, value).is_some() {
            return Err(format!("{shown} is set twice"));
        }
        Ok(())
    }
}
