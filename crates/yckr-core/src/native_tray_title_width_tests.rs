#![allow(clippy::expect_used)]

use crate::native_config::NativeApplication;
use serde_json::{Value, json};

struct NativeTrayTitleWidthTests;

impl NativeTrayTitleWidthTests {
    const RULE: &'static str = "Manifest tac.application.tray.titleWidth must contain 1 to 127 UTF-8 bytes without control characters, such as \"100% 12.0 cores\".";

    fn discover(width: &Value) -> Result<NativeApplication, String> {
        let root = tempfile::tempdir().expect("project folder");
        let manifest = json!({ "tac": { "application": { "tray": { "icon": "/tray.png", "titleWidth": width } } } });
        std::fs::create_dir_all(root.path().join("client")).expect("client folder");
        std::fs::write(
            root.path().join("client/manifest.json"),
            manifest.to_string(),
        )
        .expect("manifest");
        NativeApplication::discover(root.path()).map_err(|failure| failure.to_string())
    }

    fn assert_refused(width: &Value) {
        let text = Self::discover(width).expect_err("invalid title width");
        assert!(text.contains("YC1601"), "{width}: {text}");
        assert!(text.contains(Self::RULE), "{width}: {text}");
    }
}

#[test]
fn a_tray_item_keeps_its_title_width_sample() {
    let mut application =
        NativeTrayTitleWidthTests::discover(&json!("100% 12.0 cores")).expect("valid tray");
    let tray = application.trays.pop().expect("declared tray");
    assert_eq!(tray.title_width.as_deref(), Some("100% 12.0 cores"));
}

#[test]
fn a_tray_item_without_a_title_width_follows_its_title() {
    let root = tempfile::tempdir().expect("project folder");
    let manifest = json!({ "tac": { "application": { "tray": { "icon": "/tray.png" } } } });
    std::fs::create_dir_all(root.path().join("client")).expect("client folder");
    std::fs::write(
        root.path().join("client/manifest.json"),
        manifest.to_string(),
    )
    .expect("manifest");
    let mut application = NativeApplication::discover(root.path()).expect("valid tray");
    assert_eq!(
        application.trays.pop().expect("declared tray").title_width,
        None
    );
}

#[test]
fn an_empty_title_width_is_refused() {
    NativeTrayTitleWidthTests::assert_refused(&json!(""));
}

#[test]
fn a_blank_title_width_is_refused() {
    NativeTrayTitleWidthTests::assert_refused(&json!("   "));
}

#[test]
fn a_title_width_with_a_line_break_is_refused() {
    NativeTrayTitleWidthTests::assert_refused(&json!("100%\n12 cores"));
}

#[test]
fn a_title_width_over_127_bytes_is_refused() {
    NativeTrayTitleWidthTests::assert_refused(&json!("x".repeat(128)));
}

#[test]
fn a_title_width_that_is_not_text_is_refused() {
    let text = NativeTrayTitleWidthTests::discover(&json!(120)).expect_err("number");
    assert!(text.contains("YC1601"), "{text}");
    assert!(text.contains("expected a string"), "{text}");
}
