#![allow(clippy::expect_used)]

use crate::native_config::NativeApplication;
use serde_json::{Value, json};

struct NativeTraysTests;

impl NativeTraysTests {
    fn discover(tray: &Value) -> Result<NativeApplication, String> {
        Self::discover_with(tray, &json!({}))
    }

    fn discover_with(tray: &Value, menus: &Value) -> Result<NativeApplication, String> {
        let manifest = json!({ "tac": { "application": { "tray": tray, "menus": menus } } });
        Self::discover_source(&manifest.to_string())
    }

    fn discover_source(manifest: &str) -> Result<NativeApplication, String> {
        let root = tempfile::tempdir().expect("project folder");
        std::fs::create_dir_all(root.path().join("client")).expect("client folder");
        std::fs::write(root.path().join("client/manifest.json"), manifest).expect("manifest");
        NativeApplication::discover(root.path()).map_err(|failure| failure.to_string())
    }

    fn ids(tray: &Value) -> Vec<Option<String>> {
        Self::discover(tray)
            .expect("valid tray")
            .trays
            .into_iter()
            .map(|tray| tray.id)
            .collect()
    }

    fn assert_refused(tray: &Value, expected: &str) {
        let text = Self::discover(tray).expect_err("invalid tray");
        assert!(text.contains("YC1601"), "{tray}: {text}");
        assert!(text.contains(expected), "{tray}: {text}");
    }

    fn assert_source_refused(tray: &str, expected: &str) {
        let manifest = format!("{{\"tac\":{{\"application\":{{\"tray\":{tray}}}}}}}");
        let text = Self::discover_source(&manifest).expect_err("invalid tray");
        assert!(text.contains("YC1601"), "{tray}: {text}");
        assert!(text.contains(expected), "{tray}: {text}");
    }

    fn item(id: &str) -> Value {
        json!({ "id": id, "icon": "/tray.png" })
    }

    fn with_menu(id: &str, entries: &[&str]) -> Value {
        let entries = entries
            .iter()
            .map(|entry| json!({ "id": entry, "label": "Open", "route": "/" }))
            .collect::<Vec<_>>();
        json!({ "id": id, "icon": "/tray.png", "items": entries })
    }
}

#[test]
fn an_application_without_a_tray_has_no_items() {
    assert!(NativeTraysTests::ids(&Value::Null).is_empty());
}

#[test]
fn one_item_needs_no_id() {
    assert_eq!(
        NativeTraysTests::ids(&json!({ "icon": "/tray.png" })),
        [None]
    );
}

#[test]
fn one_item_may_have_an_id() {
    assert_eq!(
        NativeTraysTests::ids(&NativeTraysTests::item("processor")),
        [Some(String::from("processor"))]
    );
}

#[test]
fn a_list_keeps_its_items_in_order() {
    let list = json!([
        NativeTraysTests::item("processor"),
        NativeTraysTests::item("memory")
    ]);
    assert_eq!(
        NativeTraysTests::ids(&list),
        [
            Some(String::from("processor")),
            Some(String::from("memory"))
        ]
    );
}

#[test]
fn the_menus_of_all_items_join_the_menu_table_in_order() {
    let application = NativeTraysTests::discover(&json!([
        NativeTraysTests::with_menu("processor", &["history"]),
        NativeTraysTests::with_menu("memory", &["clean", "details"])
    ]))
    .expect("valid tray");
    let ids = application
        .menus
        .tray
        .iter()
        .map(|entry| entry.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["history", "clean", "details"]);
}

#[test]
fn a_list_refuses_an_item_without_an_id() {
    NativeTraysTests::assert_refused(
        &json!([NativeTraysTests::item("processor"), { "icon": "/tray.png" }]),
        "every item in it needs its own id",
    );
}

#[test]
fn a_list_of_one_item_still_needs_an_id() {
    NativeTraysTests::assert_refused(
        &json!([{ "icon": "/tray.png" }]),
        "every item in it needs its own id",
    );
}

#[test]
fn a_list_refuses_the_same_id_twice() {
    NativeTraysTests::assert_refused(
        &json!([
            NativeTraysTests::item("processor"),
            NativeTraysTests::item("memory"),
            NativeTraysTests::item("processor")
        ]),
        "more than one item with the id 'processor'",
    );
}

#[test]
fn an_id_holds_only_plain_characters() {
    NativeTraysTests::assert_refused(
        &NativeTraysTests::item("two words"),
        "tac.application.tray.id must contain 1 to 64",
    );
}

#[test]
fn an_id_is_not_empty() {
    NativeTraysTests::assert_refused(
        &json!([NativeTraysTests::item("")]),
        "tac.application.tray.id must contain 1 to 64",
    );
}

#[test]
fn an_empty_list_is_refused() {
    NativeTraysTests::assert_refused(&json!([]), "a list of 1 to 16 items");
}

#[test]
fn sixteen_items_are_accepted() {
    let list = (0..16)
        .map(|index| NativeTraysTests::item(&format!("item{index}")))
        .collect::<Vec<_>>();
    assert_eq!(NativeTraysTests::ids(&Value::Array(list)).len(), 16);
}

#[test]
fn seventeen_items_are_refused() {
    let list = (0..17)
        .map(|index| NativeTraysTests::item(&format!("item{index}")))
        .collect::<Vec<_>>();
    NativeTraysTests::assert_refused(&Value::Array(list), "a list of 1 to 16 items");
}

#[test]
fn two_tray_menus_refuse_the_same_item_id() {
    NativeTraysTests::assert_refused(
        &json!([
            NativeTraysTests::with_menu("processor", &["refresh"]),
            NativeTraysTests::with_menu("memory", &["refresh"])
        ]),
        "Two tray menus have an item with the id 'refresh'",
    );
}

#[test]
fn all_tray_menus_together_hold_at_most_thirty_two_items() {
    let names = (0..33)
        .map(|index| format!("entry{index}"))
        .collect::<Vec<_>>();
    let names = names.iter().map(String::as_str).collect::<Vec<_>>();
    NativeTraysTests::assert_refused(
        &json!([
            NativeTraysTests::with_menu("processor", &names[..17]),
            NativeTraysTests::with_menu("memory", &names[17..])
        ]),
        "together may declare at most 32 items",
    );
}

#[test]
fn a_list_item_refuses_an_id_of_the_window_menus() {
    let error = NativeTraysTests::discover_with(
        &json!([NativeTraysTests::with_menu("processor", &["refresh"])]),
        &json!({ "file": [{ "id": "refresh", "label": "Refresh", "route": "/" }] }),
    )
    .expect_err("shared id");
    assert!(error.contains("must differ from the ids"), "{error}");
}

#[test]
fn a_list_item_refuses_an_unknown_member() {
    NativeTraysTests::assert_refused(
        &json!([{ "id": "processor", "icon": "/tray.png", "click": "menu" }]),
        "unknown field `click`",
    );
}

#[test]
fn a_text_is_not_a_tray() {
    NativeTraysTests::assert_refused(
        &json!("/tray.png"),
        "expected one tray item or a list of tray items",
    );
}

#[test]
fn one_item_refuses_a_member_that_is_written_twice() {
    NativeTraysTests::assert_source_refused(
        r#"{"icon":"/first.png","icon":"/second.png"}"#,
        "duplicate field `icon`",
    );
}

#[test]
fn a_list_item_refuses_a_member_that_is_written_twice() {
    NativeTraysTests::assert_source_refused(
        r#"[{"id":"processor","id":"memory","icon":"/tray.png"}]"#,
        "duplicate field `id`",
    );
}

#[test]
fn an_error_in_one_item_names_its_place_in_the_file() {
    NativeTraysTests::assert_source_refused(
        "{\n\"icon\":\"/tray.png\",\n\"popover\":true}",
        "at line 3 column 9",
    );
}
