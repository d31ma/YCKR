#![allow(clippy::expect_used)]

use super::TestProfile;
use super::continuous_integration::ContinuousIntegration;
use std::path::Path;

fn write(folder: &Path, name: &str, text: &str) {
    std::fs::write(folder.join(name), text).expect("profile file");
}

fn loaded(base: Option<&str>, local: Option<&str>) -> TestProfile {
    let root = tempfile::tempdir().expect("root");
    if let Some(text) = base {
        write(root.path(), "application.test.json", text);
    }
    if let Some(text) = local {
        write(root.path(), "application.test.local.json", text);
    }
    TestProfile::load_from(root.path()).expect("profile")
}

fn refusal(base: &str) -> String {
    let root = tempfile::tempdir().expect("root");
    write(root.path(), "application.test.json", base);
    TestProfile::load_from(root.path())
        .err()
        .expect("the profile is refused")
        .to_string()
}

#[test]
fn missing_files_give_the_defaults() {
    let profile = loaded(None, None);
    assert!(!profile.require_toolchains("units"));
    assert!((profile.time_scale() - 1.0).abs() < f64::EPSILON);
    assert_eq!(profile.is_ci(), ContinuousIntegration::is_set());
    assert!(profile.cohesion_files().is_empty());
    assert_eq!(profile.cohesion_root(), ".");
    assert!(profile.design_roots().is_empty());
    assert!(profile.duplication_roots().is_empty());
}

#[test]
fn the_committed_file_gives_its_values() {
    let profile = loaded(
        Some(
            r#"{"test":{"ci":true,"timeScale":3,"require":{"toolchains":{"units":true}},
            "cohesion":{"files":["a.ts"],"root":"/projects/shop"},
            "design":{"roots":["/projects/one"]},"duplication":{"roots":["/projects/two"]}}}"#,
        ),
        None,
    );
    assert!(profile.require_toolchains("units"));
    assert!(!profile.require_toolchains("browser"));
    assert!((profile.time_scale() - 3.0).abs() < f64::EPSILON);
    assert!(profile.is_ci());
    assert_eq!(profile.cohesion_files(), ["a.ts"]);
    assert_eq!(profile.cohesion_root(), "/projects/shop");
    assert_eq!(profile.design_roots(), ["/projects/one"]);
    assert_eq!(profile.duplication_roots(), ["/projects/two"]);
}

#[test]
fn the_local_file_wins_merges_objects_and_replaces_lists() {
    let profile = loaded(
        Some(
            r#"{"test":{"timeScale":2,"require":{"toolchains":{"units":true}},
            "design":{"roots":["/one","/two"]}}}"#,
        ),
        Some(
            r#"{"test":{"timeScale":4.5,"require":{"toolchains":{"browser":true}},
            "design":{"roots":["/three"]}}}"#,
        ),
    );
    assert!((profile.time_scale() - 4.5).abs() < f64::EPSILON);
    assert!(profile.require_toolchains("units"));
    assert!(profile.require_toolchains("browser"));
    assert_eq!(profile.design_roots(), ["/three"]);
}

#[test]
fn the_local_file_alone_is_read() {
    let profile = loaded(None, Some(r#"{"test":{"ci":true}}"#));
    assert!(profile.is_ci());
}

#[test]
fn unknown_keys_are_accepted() {
    let profile = loaded(
        Some(
            r#"{"product":{"name":"shop"},"test":{"allowSystemDisk":true,"require":{"egressConfinement":true}}}"#,
        ),
        None,
    );
    assert!(!profile.require_toolchains("units"));
}

#[test]
fn a_switch_that_is_not_true_or_false_is_refused() {
    let message = refusal(r#"{"test":{"ci":"yes"}}"#);
    assert!(message.contains("application.test.json"), "{message}");
}

#[test]
fn a_time_scale_that_is_not_a_number_is_refused() {
    let message = refusal(r#"{"test":{"timeScale":"2"}}"#);
    assert!(message.contains("application.test.json"), "{message}");
}

#[test]
fn a_toolchain_switch_that_is_not_true_or_false_is_refused() {
    let message = refusal(r#"{"test":{"require":{"toolchains":{"units":1}}}}"#);
    assert!(message.contains("application.test.json"), "{message}");
}

#[test]
fn a_list_that_holds_other_values_than_text_is_refused() {
    let message = refusal(r#"{"test":{"design":{"roots":[1]}}}"#);
    assert!(message.contains("application.test.json"), "{message}");
}

#[test]
fn a_file_that_is_not_an_object_is_refused() {
    let message = refusal(r#"[{"test":{"ci":true}}]"#);
    assert!(message.contains("application.test.json"), "{message}");
}

#[test]
fn a_file_that_is_not_json_is_refused() {
    let message = refusal("{");
    assert!(message.contains("application.test.json"), "{message}");
}

#[test]
fn a_wrong_value_in_the_local_file_names_that_file() {
    let root = tempfile::tempdir().expect("root");
    write(
        root.path(),
        "application.test.local.json",
        r#"{"test":{"ci":1}}"#,
    );
    let message = TestProfile::load_from(root.path())
        .err()
        .expect("the profile is refused")
        .to_string();
    assert!(message.contains("application.test.local.json"), "{message}");
}

#[test]
fn the_root_is_the_nearest_folder_with_the_profile() {
    let root = tempfile::tempdir().expect("root");
    write(
        root.path(),
        "application.test.json",
        r#"{"test":{"timeScale":7}}"#,
    );
    let start = root.path().join("crates").join("shop");
    std::fs::create_dir_all(&start).expect("crate folder");
    let profile = TestProfile::load(&start).expect("profile");
    assert!((profile.time_scale() - 7.0).abs() < f64::EPSILON);
}

#[test]
fn the_root_is_the_workspace_folder_without_a_profile() {
    let root = tempfile::tempdir().expect("root");
    write(root.path(), "Cargo.toml", "[workspace]\nmembers = []\n");
    write(
        root.path(),
        "application.test.local.json",
        r#"{"test":{"timeScale":6}}"#,
    );
    let start = root.path().join("crates").join("shop");
    std::fs::create_dir_all(&start).expect("crate folder");
    write(&start, "Cargo.toml", "[package]\nname = \"shop\"\n");
    let profile = TestProfile::load(&start).expect("profile");
    assert!((profile.time_scale() - 6.0).abs() < f64::EPSILON);
}

#[test]
fn a_start_without_a_root_above_it_is_refused() {
    let start = Path::new("/");
    let message = TestProfile::load(start).err().expect("no root").to_string();
    assert!(message.contains("application.test.json"), "{message}");
}

#[test]
fn this_repository_has_a_readable_profile() {
    let profile = TestProfile::load(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("profile");
    assert!(profile.time_scale() > 0.0);
}

#[test]
fn the_ci_variable_counts_only_when_it_says_yes() {
    assert!(!ContinuousIntegration::means_yes(""));
    assert!(!ContinuousIntegration::means_yes("0"));
    assert!(!ContinuousIntegration::means_yes("false"));
    assert!(!ContinuousIntegration::means_yes("FALSE"));
    assert!(ContinuousIntegration::means_yes("1"));
    assert!(ContinuousIntegration::means_yes("true"));
}
