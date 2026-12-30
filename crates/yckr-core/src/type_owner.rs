#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TypeOwner {
    #[default]
    Unknown,
    Method,
    Model,
}
