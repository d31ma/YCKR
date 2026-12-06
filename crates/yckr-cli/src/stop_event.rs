use crate::signal_name::SignalName;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StopEvent {
    signal: SignalName,
}

impl StopEvent {
    pub(crate) const fn new(signal: SignalName) -> Self {
        Self { signal }
    }

    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.signal.as_str()
    }

    #[must_use]
    pub const fn forced_exit_code(&self) -> i32 {
        self.signal.forced_exit_code()
    }
}
