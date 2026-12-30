#![allow(clippy::expect_used)]

use serde_json::Value;
use yckr_core::safe_path::{safe_path, written_path, written_value};

struct SharedTable;

impl SharedTable {
    const PATHS: &str = include_str!("fixtures/request-paths.json");
    const VALUES: &str = include_str!("fixtures/path-values.json");

    fn check(table: &str, name: &str, write: fn(&str) -> Option<String>) {
        let rows: Vec<Value> = serde_json::from_str(table).expect("shared table");
        for row in &rows {
            let text = row[name].as_str().expect("text");
            assert_eq!(write(text).as_deref(), row["written"].as_str(), "{text:?}");
        }
    }
}

#[test]
fn a_request_path_is_written_by_the_shared_table() {
    SharedTable::check(SharedTable::PATHS, "path", written_path);
}

#[test]
fn a_path_value_is_written_by_the_shared_table() {
    SharedTable::check(SharedTable::VALUES, "value", written_value);
}

#[test]
fn a_written_path_does_not_change_when_it_is_written_again() {
    let once = written_path("/articles/Café 100%25").expect("written path");
    assert_eq!(written_path(&once), Some(once));
}

#[test]
fn the_length_limits_count_bytes_before_the_path_is_written() {
    assert!(safe_path(&format!("/{}", " ".repeat(2047))));
    assert!(!safe_path(&format!("/{}", "a".repeat(2048))));
    assert!(!safe_path(&format!("/{}", "é".repeat(1024))));
    assert!(written_value(&"é".repeat(128)).is_some());
    assert!(written_value(&"é".repeat(129)).is_none());
}
