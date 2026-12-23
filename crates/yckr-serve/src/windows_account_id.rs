use std::io;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use crate::windows_system_program::WindowsSystemProgram;

pub struct WindowsAccountId;

impl WindowsAccountId {
    const PROGRAM: &'static str = "whoami.exe";
    const ARGUMENTS: [&'static str; 4] = ["/user", "/fo", "csv", "/nh"];
    const ID_START: &'static str = "S-1-";
    const QUOTE: char = '"';
    const FIELD_SEPARATOR: char = ',';
    const PART_SEPARATOR: char = '-';
    const MINIMUM_PARTS: usize = 2;
    const BOTH: [bool; 2] = [true, true];

    pub fn current() -> io::Result<String> {
        static VALUE: OnceLock<String> = OnceLock::new();
        Self::known_or_asked(&VALUE)
    }

    fn known_or_asked(value: &OnceLock<String>) -> io::Result<String> {
        value
            .get()
            .cloned()
            .map_or_else(|| Self::remember(value), Ok)
    }

    fn remember(value: &OnceLock<String>) -> io::Result<String> {
        let account = Self::ask()?;
        Ok(value.get_or_init(|| account).clone())
    }

    fn ask() -> io::Result<String> {
        let program = WindowsSystemProgram::path(Self::PROGRAM)?;
        Self::ask_program(&program)
    }

    fn ask_program(program: &Path) -> io::Result<String> {
        let output = Command::new(program)
            .args(Self::ARGUMENTS)
            .output()
            .map_err(|error| Self::not_started(program, &error))?;
        WindowsSystemProgram::require_success(Self::PROGRAM, &output)?;
        Self::account_id_from(&String::from_utf8_lossy(&output.stdout))
    }

    fn not_started(program: &Path, error: &io::Error) -> io::Error {
        WindowsSystemProgram::failure(&format!(
            "{} could not be started: {error}",
            program.display()
        ))
    }

    fn account_id_from(text: &str) -> io::Result<String> {
        let line = text.trim_end().lines().last().unwrap_or_default();
        let field = line
            .trim()
            .rsplit(Self::FIELD_SEPARATOR)
            .next()
            .unwrap_or_default();
        Self::unquoted(field)
            .filter(|account| Self::is_account_id(account))
            .map(str::to_owned)
            .ok_or_else(|| WindowsSystemProgram::failure("whoami did not give a valid account id"))
    }

    fn unquoted(field: &str) -> Option<&str> {
        field
            .strip_prefix(Self::QUOTE)
            .and_then(|rest| rest.strip_suffix(Self::QUOTE))
    }

    fn is_account_id(text: &str) -> bool {
        let parts: Vec<&str> = text
            .strip_prefix(Self::ID_START)
            .unwrap_or_default()
            .split(Self::PART_SEPARATOR)
            .collect();
        let checks = [
            parts.len() >= Self::MINIMUM_PARTS,
            parts.iter().all(|part| Self::is_number(part)),
        ];
        checks == Self::BOTH
    }

    fn is_number(part: &str) -> bool {
        let checks = [
            !part.is_empty(),
            part.bytes().all(|byte| byte.is_ascii_digit()),
        ];
        checks == Self::BOTH
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::WindowsAccountId;

    #[test]
    fn the_account_id_is_the_last_quoted_field_of_the_last_line() {
        let text = "\"sample-pc\\user\",\"S-1-5-21-111-222-333-1000\"\r\n";
        let account = WindowsAccountId::account_id_from(text).expect("account id");
        assert_eq!(account, "S-1-5-21-111-222-333-1000");
    }

    #[test]
    fn an_entra_id_account_line_gives_its_id() {
        let text = "\"azuread\\user\",\"S-1-12-1-1234567890-1234567890-1234567890-1234567890\"\r\n";
        let account = WindowsAccountId::account_id_from(text).expect("account id");
        assert_eq!(
            account,
            "S-1-12-1-1234567890-1234567890-1234567890-1234567890"
        );
    }

    #[test]
    fn a_comma_in_the_account_name_does_not_matter() {
        let text = "\"azuread\\last, first\",\"S-1-12-1-4294967295-1-2-3\"\r\n";
        let account = WindowsAccountId::account_id_from(text).expect("account id");
        assert_eq!(account, "S-1-12-1-4294967295-1-2-3");
    }

    #[test]
    fn a_line_without_an_account_id_is_refused() {
        assert!(WindowsAccountId::account_id_from("\"sample-pc\\user\",\"user\"\r\n").is_err());
    }

    #[test]
    fn an_account_id_with_other_characters_is_refused() {
        assert!(WindowsAccountId::account_id_from("\"a\",\"S-1-5-21-1)(A;;FA;;;WD\"").is_err());
        assert!(WindowsAccountId::account_id_from("\"a\",\"S-1-5\"").is_err());
        assert!(WindowsAccountId::account_id_from("\"a\",S-1-5-21-1").is_err());
        assert!(WindowsAccountId::account_id_from("\"a\",\"S-1-5-+21\"").is_err());
    }

    #[test]
    fn empty_output_is_refused() {
        assert!(WindowsAccountId::account_id_from("").is_err());
    }

    #[test]
    fn a_program_that_cannot_start_is_refused_not_missing() {
        let program = std::path::Path::new(r"C:\no\such\folder\whoami.exe");
        let error = WindowsAccountId::ask_program(program).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(
            error.to_string().contains("could not be started"),
            "{error}"
        );
    }

    #[test]
    fn whoami_reports_an_account_id_for_this_process() {
        let account = WindowsAccountId::current().expect("account id");
        assert!(WindowsAccountId::is_account_id(&account), "{account}");
    }
}
