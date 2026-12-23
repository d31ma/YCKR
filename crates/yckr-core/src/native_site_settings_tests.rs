#![allow(clippy::expect_used)]

use crate::native_site::SiteSettings;
use crate::viewport_fit::ViewportFit;
use serde_json::{Value, json};

fn load(member: &Value) -> Result<SiteSettings, String> {
    let manifest = json!({ "name": "Shop", "tac": member }).to_string();
    SiteSettings::from_captured_manifest(Some(manifest.as_bytes()))
        .map_err(|failure| failure.to_string())
}

fn settings(member: &Value) -> SiteSettings {
    load(member).expect("settings")
}

fn refusal(member: &Value) -> String {
    load(member).expect_err("the manifest must be refused")
}

#[test]
fn a_page_names_its_keywords_and_its_author() {
    let site = settings(&json!({ "metadata": {
        "defaults": { "author": "Ada", "keywords": ["maps", "routes"] },
        "routes": { "/about": { "keywords": ["team"] } }
    } }));
    let about = site.metadata.for_route("/about").expect("about");
    assert_eq!(about.author.as_deref(), Some("Ada"));
    assert_eq!(about.keywords, ["team"]);
    let home = site.metadata.for_route("/").expect("home");
    assert_eq!(home.keywords, ["maps", "routes"]);
}

#[test]
fn a_page_links_to_its_other_languages() {
    let site = settings(
        &json!({ "origin": "https://example.com", "metadata": { "routes": {
        "/about": { "languages": { "fr": "/fr/about", "x-default": "https://example.org/about" } }
    } } }),
    );
    let about = site.metadata.for_route("/about").expect("about");
    assert_eq!(about.languages["fr"], "https://example.com/fr/about");
    assert_eq!(about.languages["x-default"], "https://example.org/about");
    assert!(site.metadata.for_route("/").is_none());
}

#[test]
fn a_language_link_needs_a_tag_and_an_address() {
    for (tag, address) in [
        ("", "/fr"),
        ("fr--CA", "/fr"),
        ("fr\"", "/fr"),
        ("fr", "fr/about"),
        ("fr", "//example.com/fr"),
        ("fr", "javascript:alert(1)"),
        ("fr", "/fr about"),
    ] {
        let message = refusal(&json!({ "metadata": { "routes": {
            "/about": { "languages": { tag: address } }
        } } }));
        assert!(message.contains("languages for '/about'"), "{message}");
    }
    let message = refusal(&json!({ "metadata": { "defaults": {
        "languages": { "fr": "/fr" }
    } } }));
    assert!(message.contains("tac.metadata.routes"), "{message}");
}

#[test]
fn the_viewport_may_cover_the_whole_screen() {
    let standard = "width=device-width, initial-scale=1";
    assert_eq!(settings(&json!({})).viewport_fit.content(), standard);
    let site = settings(&json!({ "viewportFit": "cover" }));
    assert_eq!(site.viewport_fit, ViewportFit::Cover);
    assert_eq!(
        site.viewport_fit.content(),
        format!("{standard}, viewport-fit=cover")
    );
    assert!(load(&json!({ "viewportFit": "full" })).is_err());
}

#[test]
fn a_site_says_if_it_uses_native_views() {
    assert_eq!(settings(&json!({})).native_views, None);
    for enabled in [true, false] {
        let site = settings(&json!({ "nativeViews": { "enabled": enabled } }));
        assert_eq!(site.native_views, Some(enabled));
    }
    assert!(load(&json!({ "nativeViews": { "on": true } })).is_err());
}
