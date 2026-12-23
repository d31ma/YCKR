use rustix::time::{ClockId, clock_gettime};
use std::time::Duration;

pub(super) struct ProcessorTime {
    begun: Duration,
}

impl ProcessorTime {
    pub(super) fn begin() -> Self {
        Self { begun: Self::now() }
    }

    pub(super) fn used(&self) -> Duration {
        Self::now().saturating_sub(self.begun)
    }

    fn now() -> Duration {
        Duration::try_from(clock_gettime(ClockId::ThreadCPUTime)).unwrap_or(Duration::MAX)
    }
}
