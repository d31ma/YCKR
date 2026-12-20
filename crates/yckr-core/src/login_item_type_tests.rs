use crate::event_resource::EventResource;
use crate::rust_construction::RustConstruction;
use crate::web_api_clients::WebApiClients;

#[test]
fn the_login_item_is_an_injected_native_type() {
    assert!(WebApiClients::native_capabilities().contains("LoginItem"));
    assert!(WebApiClients::companion_resources().contains("LoginItem"));
    assert!(WebApiClients::is_client_type("LoginItem"));
}

#[test]
fn a_rust_service_gets_the_login_item_from_the_host() {
    assert!(RustConstruction::BUILTIN_PROVIDERS.contains(&"LoginItem"));
}

#[test]
fn a_page_names_the_login_item_resource() {
    assert!(EventResource::CLIENT_NAMES.contains(&"loginItem"));
}
