use serde_json::Value;
use std::fmt::Write as _;

pub struct PathTable;

impl PathTable {
    const PATHS: &str = include_str!("../../../yckr-core/tests/fixtures/request-paths.json");
    const VALUES: &str = include_str!("../../../yckr-core/tests/fixtures/path-values.json");

    pub fn lines() -> Vec<String> {
        [
            Self::rows(Self::PATHS, "path"),
            Self::rows(Self::VALUES, "value"),
            Self::limits(),
        ]
        .concat()
    }

    pub fn value_lines() -> Vec<String> {
        Self::lines()
            .into_iter()
            .filter(|line| line.starts_with("value"))
            .collect()
    }

    fn rows(table: &str, kind: &str) -> Vec<String> {
        let rows: Vec<Value> = serde_json::from_str(table).expect("shared table");
        rows.iter()
            .map(|row| {
                let text = row[kind].as_str().expect("text");
                Self::line(kind, text, row["written"].as_str())
            })
            .collect()
    }

    fn limits() -> Vec<String> {
        let longest = format!("/{}", "a".repeat(2047));
        let mark = "/\u{301}";
        vec![
            Self::line("path", &longest, Some(&longest)),
            Self::line("path", &format!("{longest}a"), None),
            Self::line("path", &format!("/{}", "é".repeat(1024)), None),
            Self::line("path", &format!("/a{mark}"), Some("/a/%CC%81")),
            Self::line("path", &format!("/a/..{mark}"), None),
            Self::line("value", &"é".repeat(128), Some(&"%C3%A9".repeat(128))),
            Self::line("value", &"é".repeat(129), None),
        ]
    }

    fn line(kind: &str, text: &str, written: Option<&str>) -> String {
        let answer = written.map_or_else(|| String::from("refused"), Self::hexadecimal);
        format!("{kind}\t{}\t{answer}\n", Self::hexadecimal(text))
    }

    fn hexadecimal(text: &str) -> String {
        let mut digits = String::new();
        for byte in text.bytes() {
            write!(digits, "{byte:02x}").expect("text buffer");
        }
        digits
    }
}
