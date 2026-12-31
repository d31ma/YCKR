use crate::language_tools::LanguageTools;
use std::process::{Command, Output, Stdio};
use yckr_core::tool_skip::ToolSkip;

pub struct LanguageProgram {
    folder: tempfile::TempDir,
    rows: usize,
}

impl LanguageProgram {
    pub fn new(tool: &str, lines: &[String]) -> Option<Self> {
        Self::available(tool).then(|| Self::with_table(lines))
    }

    pub fn file(&self, name: &str, parts: &[&str]) {
        std::fs::write(self.folder.path().join(name), parts.join("\n")).expect("program file");
    }

    pub fn run(&self, tool: &str, arguments: &[&str]) -> String {
        let output = self.output(tool, arguments);
        let printed = String::from_utf8_lossy(&output.stdout).into_owned();
        let failed = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{tool}: {printed}{failed}");
        printed
    }

    pub fn check(&self, tool: &str, arguments: &[&str]) {
        let printed = self.run(tool, arguments);
        let expected = format!("request path rules passed: {}", self.rows);
        assert!(printed.contains(&expected), "{tool}: {printed}");
    }

    pub fn check_built(&self, name: &str) {
        let program = self.folder.path().join(name);
        self.check(program.to_str().expect("program path"), &[]);
    }

    fn with_table(lines: &[String]) -> Self {
        let program = Self {
            folder: tempfile::tempdir().expect("program folder"),
            rows: lines.len(),
        };
        std::fs::write(program.folder.path().join("table.txt"), lines.concat())
            .expect("table file");
        program
    }

    fn output(&self, tool: &str, arguments: &[&str]) -> Output {
        Command::new(tool)
            .args(arguments)
            .current_dir(self.folder.path())
            .env("GOTOOLCHAIN", "local")
            .env("GOPROXY", "off")
            .env("GOWORK", "off")
            .env("GOFLAGS", "")
            .output()
            .expect("language tool")
    }

    pub fn answers(tool: &str, version: &str) -> bool {
        Command::new(tool)
            .arg(version)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    fn available(tool: &str) -> bool {
        let available = LanguageTools::is_available(tool);
        if !available {
            ToolSkip::report(tool);
        }
        available
    }
}
