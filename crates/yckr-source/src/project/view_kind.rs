#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewKind {
    Tac,
}

impl ViewKind {
    pub(super) fn is_client_view(name: &str) -> bool {
        yckr_core::page_file_name::PageFileName::is_view(name)
    }

    pub(super) fn is_client_file(name: &str) -> bool {
        yckr_core::page_file_name::PageFileName::extension(name).is_some()
    }
}
