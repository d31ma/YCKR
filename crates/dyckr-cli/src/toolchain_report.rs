use serde::Serialize;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use yckr_core::failure::{Failure, diagnostic, source_span};
use yckr_source::toolchain::Toolchain;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ToolchainReport {
    pub contract_version: u8,
    pub toolchains: Vec<Toolchain>,
}

impl ToolchainReport {
    const CONTRACT_VERSION: u8 = 1;
    const MISSING_PROJECT: u16 = 1601;
    const NOT_READY_STATUS: i32 = 1;

    #[must_use]
    pub fn new(toolchains: Vec<Toolchain>) -> Self {
        Self {
            contract_version: Self::CONTRACT_VERSION,
            toolchains,
        }
    }

    pub fn existing_project(root: &Path, product: &str) -> Result<PathBuf, Failure> {
        std::fs::canonicalize(root)
            .ok()
            .filter(|folder| folder.is_dir())
            .ok_or_else(|| Self::project_missing(root, product))
    }

    pub fn print(&self, json: bool) {
        self.write(json);
        self.exit_unless_ready();
    }

    #[must_use]
    pub fn is_ready(&self) -> bool {
        !self.toolchains.iter().any(Toolchain::blocks_the_project)
    }

    #[must_use]
    pub fn to_text(&self) -> String {
        self.empty_text().unwrap_or_else(|| self.table_text())
    }

    fn write(&self, json: bool) {
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(self).unwrap_or_else(|_| String::from("{}"))
            );
            return;
        }
        print!("{}", self.to_text());
    }

    fn exit_unless_ready(&self) {
        if self.is_ready() {
            return;
        }
        let _ = std::io::stdout().flush();
        std::process::exit(Self::NOT_READY_STATUS);
    }

    fn empty_text(&self) -> Option<String> {
        self.toolchains
            .is_empty()
            .then(|| String::from("This project needs no external toolchain.\n"))
    }

    fn table_text(&self) -> String {
        let requirement_width = self.widest(|entry| entry.requirement.len());
        let command_width = self.widest(|entry| entry.command.len());
        let mut text = String::new();
        for entry in &self.toolchains {
            entry.write_line(&mut text, requirement_width, command_width);
        }
        let ready = self
            .toolchains
            .iter()
            .filter(|entry| entry.is_ready())
            .count();
        let _ = writeln!(text, "\n{ready} of {} ready", self.toolchains.len());
        text
    }

    fn widest(&self, width: impl Fn(&Toolchain) -> usize) -> usize {
        self.toolchains.iter().map(width).max().unwrap_or(0)
    }

    fn project_missing(root: &Path, product: &str) -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(Self::MISSING_PROJECT),
            format!("Cannot inspect project '{}'.", root.display()),
            Some(format!("Point {product} doctor at a project directory.")),
            source_span("doctor", 0, 6),
        ))
    }
}
