#[derive(Clone, Debug)]
pub(crate) struct RegistrationFailure {
    pub(crate) error_kind: String,
    pub(crate) raw_os_error: Option<i32>,
}
