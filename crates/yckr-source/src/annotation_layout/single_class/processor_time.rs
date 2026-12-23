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

    #[cfg(unix)]
    fn now() -> Duration {
        use rustix::time::{ClockId, clock_gettime};
        Duration::try_from(clock_gettime(ClockId::ThreadCPUTime)).unwrap_or(Duration::MAX)
    }

    #[cfg(windows)]
    #[allow(clippy::expect_used)]
    fn now() -> Duration {
        const NANOSECONDS_PER_TICK: u64 = 100;
        let script = format!(
            "(Get-Process -Id {}).TotalProcessorTime.Ticks",
            std::process::id()
        );
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .expect("powershell runs");
        let ticks: u64 = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .expect("powershell prints the processor time in ticks");
        Duration::from_nanos(ticks * NANOSECONDS_PER_TICK)
    }
}
