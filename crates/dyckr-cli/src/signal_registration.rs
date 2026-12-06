use crate::registration_failure::RegistrationFailure;
use crate::signal_name::SignalName;
use std::io;

#[derive(Clone, Debug)]
pub(crate) struct SignalRegistration {
    pub(crate) signal: SignalName,
    pub(crate) failure: Option<RegistrationFailure>,
}

impl SignalRegistration {
    pub(crate) const fn installed(signal: SignalName) -> Self {
        Self {
            signal,
            failure: None,
        }
    }

    pub(crate) fn unavailable(signal: SignalName, error: &io::Error) -> Self {
        Self {
            signal,
            failure: Some(RegistrationFailure {
                error_kind: format!("{:?}", error.kind()).to_ascii_lowercase(),
                raw_os_error: error.raw_os_error(),
            }),
        }
    }
}
