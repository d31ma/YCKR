#![allow(clippy::expect_used)]

use crate::native_config::NativeApplication;
use crate::native_tray_material::NativeTrayMaterial;
use serde_json::{Value, json};

struct NativeTrayRulesTests;

impl NativeTrayRulesTests {
    fn discover(application: &Value, grants: &Value) -> Result<NativeApplication, String> {
        let manifest =
            json!({ "tac": { "nativeCapabilities": grants, "application": application } });
        let root = tempfile::tempdir().expect("project folder");
        std::fs::create_dir_all(root.path().join("client")).expect("client folder");
        std::fs::write(
            root.path().join("client/manifest.json"),
            manifest.to_string(),
        )
        .expect("manifest");
        NativeApplication::discover(root.path()).map_err(|failure| failure.to_string())
    }

    fn assert_refused(application: &Value, grants: &Value, expected: &str) {
        let text = Self::discover(application, grants).expect_err("invalid tray");
        assert!(text.contains("YC1601"), "{application}: {text}");
        assert!(text.contains(expected), "{application}: {text}");
    }

    fn shared(id: &str) -> Value {
        json!({ "id": id, "icon": "/tray.png", "window": "shared" })
    }

    fn page() -> Value {
        json!({ "page": "/", "material": "popover" })
    }
}

#[test]
fn two_items_use_the_shared_tray_window() {
    let application = NativeTrayRulesTests::discover(
        &json!({ "trayWindow": NativeTrayRulesTests::page(), "tray": [NativeTrayRulesTests::shared("cpu"), NativeTrayRulesTests::shared("disk")] }),
        &json!([]),
    )
    .expect("valid shared window");
    let window = application.tray_window.as_ref().expect("tray window");
    assert_eq!(window.material, NativeTrayMaterial::Popover);
    assert!(application.trays[0].uses_shared_window());
    assert_eq!(application.window_of(&application.trays[1]), Some(window));
}

#[test]
fn a_shared_item_needs_the_tray_window() {
    NativeTrayRulesTests::assert_refused(
        &json!({ "tray": [NativeTrayRulesTests::shared("cpu")] }),
        &json!([]),
        "uses the shared tray window, but tac.application.trayWindow is missing",
    );
}

#[test]
fn a_tray_window_that_no_item_uses_is_refused() {
    NativeTrayRulesTests::assert_refused(
        &json!({ "trayWindow": NativeTrayRulesTests::page(), "tray": { "icon": "/tray.png" } }),
        &json!([]),
        "No tray item uses tac.application.trayWindow",
    );
}

#[test]
fn a_window_string_other_than_shared_is_refused() {
    NativeTrayRulesTests::assert_refused(
        &json!({ "tray": { "icon": "/tray.png", "window": "own" } }),
        &json!([]),
        "shared",
    );
}

#[test]
fn an_unknown_material_is_refused() {
    NativeTrayRulesTests::assert_refused(
        &json!({ "tray": { "icon": "/tray.png", "window": { "page": "/", "material": "glass" } } }),
        &json!([]),
        "opaque",
    );
}

#[test]
fn the_material_is_opaque_by_default() {
    let application = NativeTrayRulesTests::discover(
        &json!({ "tray": { "icon": "/tray.png", "window": { "page": "/" } } }),
        &json!([]),
    )
    .expect("valid window");
    let window = application
        .window_of(&application.trays[0])
        .expect("window");
    assert_eq!(window.material, NativeTrayMaterial::Opaque);
}

#[test]
fn the_quit_grant_is_accepted() {
    let application = NativeTrayRulesTests::discover(&json!({}), &json!(["quit"])).expect("grant");
    assert_eq!(application.native_capabilities, vec![String::from("quit")]);
}

#[test]
fn an_item_without_a_menu_and_with_the_quit_grant_is_accepted() {
    let application = NativeTrayRulesTests::discover(
        &json!({ "trayWindow": NativeTrayRulesTests::page(), "tray": [{ "id": "cpu", "icon": "/tray.png", "window": "shared", "menu": false }] }),
        &json!(["quit"]),
    )
    .expect("valid item without menu");
    assert!(!application.trays[0].menu);
}

#[test]
fn an_item_without_a_menu_needs_the_quit_grant() {
    NativeTrayRulesTests::assert_refused(
        &json!({ "tray": { "icon": "/tray.png", "window": { "page": "/" }, "menu": false } }),
        &json!([]),
        "\"menu\": false needs the quit grant",
    );
}

#[test]
fn an_item_without_a_menu_needs_a_window() {
    NativeTrayRulesTests::assert_refused(
        &json!({ "tray": { "icon": "/tray.png", "menu": false } }),
        &json!(["quit"]),
        "\"menu\": false needs a tray window",
    );
}

#[test]
fn an_item_without_a_menu_declares_no_menu_items() {
    NativeTrayRulesTests::assert_refused(
        &json!({ "tray": { "icon": "/tray.png", "window": { "page": "/" }, "menu": false, "items": [{ "id": "open", "label": "Open", "route": "/" }] } }),
        &json!(["quit"]),
        "\"menu\": false cannot declare items",
    );
}

#[test]
fn every_item_has_a_menu_by_default() {
    let application =
        NativeTrayRulesTests::discover(&json!({ "tray": { "icon": "/tray.png" } }), &json!([]))
            .expect("valid item");
    assert!(application.trays[0].menu);
}
