#![allow(clippy::expect_used)]

use crate::rust_companion_crate::RustCompanionCrate;
use crate::rust_dependency::RustDependency;
use serde_json::{Value, json};
use std::path::Path;

struct RustDependencyPathTests;

impl RustDependencyPathTests {
    const SHAPE_RULE: &'static str = "an object with either \"version\" or \"path\"";
    const PATH_RULE: &'static str = "is not a folder inside the project";
    const LONGEST_PATH: usize = 256;

    fn declaration(dependency: &Value) -> RustCompanionCrate {
        serde_json::from_value(json!({ "dependencies": { "probe": dependency } }))
            .expect("declaration")
    }

    fn manifest(declaration: &RustCompanionCrate) -> String {
        declaration.manifest(Path::new("/stage/companion.rs"), &["cdylib"], &[])
    }

    fn assert_accepted(path: &str) {
        let declaration = Self::declaration(&json!({ "path": path }));
        assert_eq!(declaration.problem(), None, "{path:?}");
        assert_eq!(
            declaration.dependencies["probe"].path.as_deref(),
            Some(path)
        );
    }

    fn assert_refused(path: &str) {
        let problem = Self::declaration(&json!({ "path": path }))
            .problem()
            .expect("refused path");
        let place = "tac.application.rust.dependencies.probe: the path";
        assert!(problem.starts_with(place), "{path:?}: {problem}");
        assert!(problem.contains(Self::PATH_RULE), "{path:?}: {problem}");
    }

    fn assert_shape_refused(dependency: &Value) {
        let error = serde_json::from_value::<RustDependency>(dependency.clone())
            .expect_err("refused shape")
            .to_string();
        assert!(error.contains(Self::SHAPE_RULE), "{dependency}: {error}");
    }
}

#[test]
fn a_crate_in_a_project_folder_is_accepted() {
    RustDependencyPathTests::assert_accepted("probe");
    RustDependencyPathTests::assert_accepted("crates/probe");
    RustDependencyPathTests::assert_accepted("my crates/probe-1.0_b");
    RustDependencyPathTests::assert_accepted("crates/..probe");
    RustDependencyPathTests::assert_accepted(".local/probe");
}

#[test]
fn a_path_dependency_keeps_its_features_in_the_cargo_manifest() {
    let declaration = RustDependencyPathTests::declaration(
        &json!({ "path": "crates/probe", "features": ["gpu"], "defaultFeatures": false }),
    );
    let manifest = RustDependencyPathTests::manifest(&declaration);
    let expected = "[dependencies]\nprobe = { path = \"crates/probe\", features = [\"gpu\"], default-features = false }\n";
    assert_eq!(declaration.problem(), None);
    assert!(manifest.contains(expected), "{manifest}");
}

#[test]
fn a_resolved_windows_path_is_escaped_in_the_cargo_manifest() {
    let mut declaration = RustDependencyPathTests::declaration(&json!({ "path": "crates/probe" }));
    declaration
        .dependencies
        .get_mut("probe")
        .expect("probe")
        .path = Some(String::from(r"C:\app\crates\probe"));
    let manifest = RustDependencyPathTests::manifest(&declaration);
    let expected = r#"probe = { path = "C:\\app\\crates\\probe" }"#;
    assert!(manifest.contains(expected), "{manifest}");
}

#[test]
fn an_empty_path_or_path_part_is_refused() {
    RustDependencyPathTests::assert_refused("");
    RustDependencyPathTests::assert_refused("crates//probe");
    RustDependencyPathTests::assert_refused("crates/probe/");
}

#[test]
fn an_absolute_path_is_refused() {
    RustDependencyPathTests::assert_refused("/crates/probe");
    RustDependencyPathTests::assert_refused("C:/crates/probe");
    RustDependencyPathTests::assert_refused("C:probe");
    RustDependencyPathTests::assert_refused("//server/share/probe");
}

#[test]
fn a_path_that_leaves_or_repeats_a_folder_is_refused() {
    RustDependencyPathTests::assert_refused("..");
    RustDependencyPathTests::assert_refused("../probe");
    RustDependencyPathTests::assert_refused("crates/../../probe");
    RustDependencyPathTests::assert_refused("crates/probe/..");
    RustDependencyPathTests::assert_refused(".");
    RustDependencyPathTests::assert_refused("./crates/probe");
}

#[test]
fn a_part_that_windows_reads_as_another_folder_is_refused() {
    RustDependencyPathTests::assert_refused("crates/.. /probe");
    RustDependencyPathTests::assert_refused("crates/.../probe");
    RustDependencyPathTests::assert_refused("crates/probe.");
    RustDependencyPathTests::assert_refused("crates/probe ");
}

#[test]
fn a_path_uses_only_the_forward_slash_and_plain_characters() {
    RustDependencyPathTests::assert_refused(r"crates\probe");
    RustDependencyPathTests::assert_refused(r"..\probe");
    RustDependencyPathTests::assert_refused("crates/pro\"be");
    RustDependencyPathTests::assert_refused("crates/pro\nbe");
    RustDependencyPathTests::assert_refused("crates/pro\0be");
}

#[test]
fn a_path_has_a_length_limit() {
    let longest = "a".repeat(RustDependencyPathTests::LONGEST_PATH);
    RustDependencyPathTests::assert_accepted(&longest);
    RustDependencyPathTests::assert_refused(&format!("{longest}a"));
}

#[test]
fn a_platform_dependency_has_the_same_path_rules() {
    let declaration = serde_json::from_value::<RustCompanionCrate>(
        json!({ "platformDependencies": { "macos": { "probe": { "path": "../probe" } } } }),
    )
    .expect("declaration");
    let problem = declaration.problem().expect("refused path");
    assert!(
        problem.contains("platformDependencies.macos.probe: the path"),
        "{problem}"
    );
}

#[test]
fn a_dependency_has_either_a_version_or_a_path() {
    RustDependencyPathTests::assert_shape_refused(&json!({}));
    RustDependencyPathTests::assert_shape_refused(&json!({ "features": ["gpu"] }));
    RustDependencyPathTests::assert_shape_refused(
        &json!({ "version": "=1.0.0", "path": "crates/probe" }),
    );
    RustDependencyPathTests::assert_shape_refused(
        &json!({ "version": null, "path": "crates/probe" }),
    );
    RustDependencyPathTests::assert_shape_refused(&json!({ "path": null }));
    RustDependencyPathTests::assert_shape_refused(&json!({ "path": 1 }));
    RustDependencyPathTests::assert_shape_refused(
        &json!({ "path": "crates/probe", "git": "https://example.com/probe" }),
    );
}

#[test]
fn only_a_version_dependency_needs_the_vendor_folder() {
    let path_only = RustDependencyPathTests::declaration(&json!({ "path": "crates/probe" }));
    let with_version = RustDependencyPathTests::declaration(&json!("=1.0.0"));
    assert!(path_only.uses_cargo());
    assert!(path_only.has_dependencies());
    assert!(!path_only.has_vendored_dependencies());
    assert!(with_version.has_vendored_dependencies());
}

#[test]
fn a_platform_version_dependency_needs_the_vendor_folder() {
    let mixed = serde_json::from_value::<RustCompanionCrate>(json!({
        "dependencies": { "probe": { "path": "crates/probe" } },
        "platformDependencies": { "linux": { "libc": "=0.2.189" } }
    }))
    .expect("declaration");
    assert!(mixed.has_vendored_dependencies());
}
