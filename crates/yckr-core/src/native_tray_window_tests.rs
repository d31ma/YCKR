#![allow(clippy::expect_used)]

use crate::native_config::NativeApplication;
use crate::native_route_index::{NativeRouteIndex, NativeRouteIndexEntry};
use crate::native_tray::NativeTray;
use crate::native_tray_window::NativeTrayWindow;
use serde_json::{Value, json};

struct NativeTrayWindowTests;

impl NativeTrayWindowTests {
    const PAGE_RULE: &'static str = "tac.application.tray.window.page must be the route of a page";
    const SIZE_RULE: &'static str = "tac.application.tray.window width and height must be whole numbers from 64 to 4096, such as 360 and 480.";

    fn discover(tray: &Value) -> Result<NativeApplication, String> {
        let root = tempfile::tempdir().expect("project folder");
        let manifest = json!({ "tac": { "application": { "tray": tray } } });
        std::fs::create_dir_all(root.path().join("client")).expect("client folder");
        std::fs::write(
            root.path().join("client/manifest.json"),
            manifest.to_string(),
        )
        .expect("manifest");
        NativeApplication::discover(root.path()).map_err(|failure| failure.to_string())
    }

    fn tray(tray: &Value) -> NativeTray {
        Self::discover(tray)
            .expect("valid tray")
            .trays
            .pop()
            .expect("declared tray")
    }

    fn window(window: &Value) -> NativeTrayWindow {
        Self::tray(&json!({ "icon": "/tray.png", "window": window }))
            .own_window()
            .cloned()
            .expect("declared window")
    }

    fn assert_refused(window: &Value, expected: &str) {
        let text = Self::discover(&json!({ "icon": "/tray.png", "window": window }))
            .expect_err("invalid tray window");
        assert!(text.contains("YC1601"), "{window}: {text}");
        assert!(text.contains(expected), "{window}: {text}");
    }

    fn assert_page_refused(page: &str) {
        Self::assert_refused(&json!({ "page": page }), Self::PAGE_RULE);
    }

    fn assert_size_refused(width: u32, height: u32) {
        Self::assert_refused(
            &json!({ "page": "/meters", "width": width, "height": height }),
            Self::SIZE_RULE,
        );
    }

    fn index() -> NativeRouteIndex {
        NativeRouteIndex {
            contract_version: 1,
            entry_route: String::from("/"),
            entry_document: String::from("index.html"),
            routes: vec![
                NativeRouteIndexEntry {
                    route: String::from("/"),
                    document: String::from("index.html"),
                },
                NativeRouteIndexEntry {
                    route: String::from("/meters"),
                    document: String::from("meters/index.html"),
                },
            ],
        }
    }
}

#[test]
fn a_tray_without_a_window_is_unchanged() {
    let tray = NativeTrayWindowTests::tray(&json!({ "icon": "/tray.png" }));
    let expected = NativeTray {
        id: None,
        icon: String::from("/tray.png"),
        tooltip: None,
        template: false,
        items: Vec::new(),
        close_hides_window: false,
        dock: None,
        window: None,
        menu: true,
        title_width: None,
    };
    assert_eq!(tray, expected);
}

#[test]
fn a_window_with_only_a_page_gets_the_defaults() {
    let window = NativeTrayWindowTests::window(&json!({ "page": "/meters" }));
    let expected = NativeTrayWindow {
        page: String::from("/meters"),
        width: 360,
        height: 480,
        close_on_blur: true,
        material: crate::native_tray_material::NativeTrayMaterial::Opaque,
    };
    assert_eq!(window, expected);
}

#[test]
fn a_window_keeps_every_declared_value() {
    let window = NativeTrayWindowTests::window(
        &json!({ "page": "/meters/today", "width": 600, "height": 700, "closeOnBlur": false }),
    );
    let expected = NativeTrayWindow {
        page: String::from("/meters/today"),
        width: 600,
        height: 700,
        close_on_blur: false,
        material: crate::native_tray_material::NativeTrayMaterial::Opaque,
    };
    assert_eq!(window, expected);
}

#[test]
fn the_first_page_may_be_the_window_page() {
    let window = NativeTrayWindowTests::window(&json!({ "page": "/" }));
    assert_eq!(window.page, "/");
}

#[test]
fn the_smallest_size_is_accepted() {
    let window =
        NativeTrayWindowTests::window(&json!({ "page": "/meters", "width": 64, "height": 64 }));
    assert_eq!([window.width, window.height], [64, 64]);
}

#[test]
fn the_largest_size_is_accepted() {
    let window =
        NativeTrayWindowTests::window(&json!({ "page": "/meters", "width": 4096, "height": 4096 }));
    assert_eq!([window.width, window.height], [4096, 4096]);
}

#[test]
fn a_width_below_the_limit_is_refused() {
    NativeTrayWindowTests::assert_size_refused(63, 480);
}

#[test]
fn a_height_below_the_limit_is_refused() {
    NativeTrayWindowTests::assert_size_refused(360, 63);
}

#[test]
fn a_width_above_the_limit_is_refused() {
    NativeTrayWindowTests::assert_size_refused(4097, 480);
}

#[test]
fn a_height_above_the_limit_is_refused() {
    NativeTrayWindowTests::assert_size_refused(360, 4097);
}

#[test]
fn an_empty_page_is_refused() {
    NativeTrayWindowTests::assert_page_refused("");
}

#[test]
fn a_page_without_a_first_slash_is_refused() {
    NativeTrayWindowTests::assert_page_refused("meters");
}

#[test]
fn a_page_on_another_host_is_refused() {
    NativeTrayWindowTests::assert_page_refused("https://example.com/meters");
}

#[test]
fn a_page_that_leaves_the_application_is_refused() {
    NativeTrayWindowTests::assert_page_refused("/../meters");
}

#[test]
fn a_page_with_a_query_is_refused() {
    NativeTrayWindowTests::assert_page_refused("/meters?unit=volt");
}

#[test]
fn a_page_with_a_fragment_is_refused() {
    NativeTrayWindowTests::assert_page_refused("/meters#today");
}

#[test]
fn a_page_with_a_folder_variable_is_refused() {
    NativeTrayWindowTests::assert_page_refused("/meters/_id");
}

#[test]
fn a_page_with_a_variable_in_braces_is_refused() {
    NativeTrayWindowTests::assert_page_refused("/meters/{id}");
}

#[test]
fn a_page_with_a_control_character_is_refused() {
    NativeTrayWindowTests::assert_page_refused("/meters\n");
}

#[test]
fn a_window_without_a_page_is_refused() {
    NativeTrayWindowTests::assert_refused(&json!({ "width": 600 }), "missing field `page`");
}

#[test]
fn an_unknown_member_of_the_window_is_refused() {
    NativeTrayWindowTests::assert_refused(
        &json!({ "page": "/meters", "position": "left" }),
        "unknown field `position`",
    );
}

#[test]
fn a_size_below_zero_is_refused() {
    NativeTrayWindowTests::assert_refused(
        &json!({ "page": "/meters", "width": -1 }),
        "invalid value",
    );
}

#[test]
fn a_size_with_a_fraction_is_refused() {
    NativeTrayWindowTests::assert_refused(
        &json!({ "page": "/meters", "height": 480.5 }),
        "invalid type",
    );
}

#[test]
fn a_close_on_blur_text_is_refused() {
    NativeTrayWindowTests::assert_refused(
        &json!({ "page": "/meters", "closeOnBlur": "yes" }),
        "invalid type",
    );
}

#[test]
fn a_window_that_is_only_a_text_is_refused() {
    NativeTrayWindowTests::assert_refused(&json!("/meters"), "the text \"shared\"");
}

#[test]
fn an_unknown_member_of_the_tray_is_still_refused() {
    let text = NativeTrayWindowTests::discover(&json!({ "icon": "/tray.png", "popover": {} }))
        .expect_err("unknown tray member");
    assert!(text.contains("YC1601"), "{text}");
    assert!(text.contains("unknown field `popover`"), "{text}");
}

#[test]
fn a_page_of_the_application_passes_the_route_check() {
    let window = NativeTrayWindowTests::window(&json!({ "page": "/meters" }));
    assert!(window.validate_for(&NativeTrayWindowTests::index()).is_ok());
}

#[test]
fn a_page_that_the_application_does_not_have_fails_the_route_check() {
    let window = NativeTrayWindowTests::window(&json!({ "page": "/help" }));
    let text = window
        .validate_for(&NativeTrayWindowTests::index())
        .expect_err("unknown page")
        .to_string();
    assert!(text.contains("YC1601"), "{text}");
    assert!(
        text.contains("tac.application.tray.window.page '/help' is not a page of this application. Use the route of one of its pages, such as /."),
        "{text}"
    );
}
