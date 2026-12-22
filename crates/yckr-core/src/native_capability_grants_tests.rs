#![allow(clippy::expect_used)]

use crate::native_config::NativeApplication;
use serde_json::{Value, json};

struct NativeCapabilityGrantsTests;

impl NativeCapabilityGrantsTests {
    const RULE: &'static str =
        "Manifest tac.nativeCapabilities accepts filePicker, loginItem and quit, each once.";

    fn discover(grants: &Value) -> Result<Vec<String>, String> {
        let root = tempfile::tempdir().expect("project folder");
        let manifest = json!({ "tac": { "nativeCapabilities": grants } });
        std::fs::create_dir_all(root.path().join("client")).expect("client folder");
        std::fs::write(
            root.path().join("client/manifest.json"),
            manifest.to_string(),
        )
        .expect("manifest");
        NativeApplication::discover(root.path())
            .map(|application| application.native_capabilities)
            .map_err(|failure| failure.to_string())
    }

    fn assert_accepted(grants: &[&str]) {
        let accepted = Self::discover(&json!(grants)).expect("accepted grants");
        assert_eq!(accepted, grants);
    }

    fn assert_refused(grants: &[&str]) {
        let text = Self::discover(&json!(grants)).expect_err("refused grants");
        assert!(text.contains("YC1601"), "{grants:?}: {text}");
        assert!(text.contains(Self::RULE), "{grants:?}: {text}");
    }
}

#[test]
fn the_login_item_grant_is_accepted_alone() {
    NativeCapabilityGrantsTests::assert_accepted(&["loginItem"]);
}

#[test]
fn both_grants_are_accepted_in_any_order() {
    NativeCapabilityGrantsTests::assert_accepted(&["filePicker", "loginItem"]);
    NativeCapabilityGrantsTests::assert_accepted(&["loginItem", "filePicker"]);
}

#[test]
fn the_old_manifests_read_as_before() {
    NativeCapabilityGrantsTests::assert_accepted(&[]);
    NativeCapabilityGrantsTests::assert_accepted(&["filePicker"]);
}

#[test]
fn a_repeated_grant_is_refused() {
    NativeCapabilityGrantsTests::assert_refused(&["loginItem", "loginItem"]);
    NativeCapabilityGrantsTests::assert_refused(&["filePicker", "loginItem", "filePicker"]);
}

#[test]
fn an_unknown_grant_is_refused() {
    NativeCapabilityGrantsTests::assert_refused(&["LoginItem"]);
    NativeCapabilityGrantsTests::assert_refused(&["loginItem", "camera"]);
    NativeCapabilityGrantsTests::assert_refused(&[""]);
}
