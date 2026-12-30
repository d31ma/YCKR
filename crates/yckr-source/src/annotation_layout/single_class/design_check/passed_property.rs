#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct PassedProperty<'a> {
    pub(super) component: &'a str,
    pub(super) property: &'a str,
}
