#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewKind {
    Tac,
}

impl ViewKind {
    pub(super) const CLIENT_FILE_NAME: &'static str = "tac.html";
    pub(super) const CLIENT_STEM: &'static str = "tac.";
}
