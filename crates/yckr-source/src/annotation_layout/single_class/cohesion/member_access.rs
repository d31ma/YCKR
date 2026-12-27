#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MemberAccess {
    AsWritten,
    Public,
    Private,
    PrivateUnlessWider,
}
