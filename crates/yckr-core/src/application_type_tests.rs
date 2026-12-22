use crate::event_resource::EventResource;

#[test]
fn a_page_names_the_application_resource() {
    assert!(EventResource::CLIENT_NAMES.contains(&"application"));
}
