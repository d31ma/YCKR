use serde_json::json;
use std::io::Write as _;
use std::time::Duration;
use yckr_core::failure::Failure;

pub struct RestartLog;

impl RestartLog {
    const DELAYS_MS: [u64; 5] = [500, 1_000, 2_000, 4_000, 10_000];
    const EVENT: &'static str = "runtime.backend_restart";
    const STOP_EVENT: &'static str = "runtime.backend_stop_problem";
    pub const START_FAILED: &'static str = "the new backend server did not start";

    #[must_use]
    pub fn delay(attempt: usize) -> Duration {
        let index = attempt.saturating_sub(1).min(Self::DELAYS_MS.len() - 1);
        Duration::from_millis(Self::DELAYS_MS[index])
    }

    pub fn show_once(shown: &mut Option<String>, failure: &Failure) {
        let text = failure.to_string();
        if shown.as_deref() != Some(text.as_str()) {
            eprint!("{text}");
            *shown = Some(text);
        }
    }

    pub fn log_restart(attempt: usize, delay: Duration, reason: &str) {
        let delay_ms = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
        let event = json!({
            "event": Self::EVENT,
            "event_version": 1,
            "attempt": attempt,
            "delay_ms": delay_ms,
            "reason": reason,
        });
        Self::write_event(event);
    }

    pub fn log_stop_problem(reason: &str) {
        let event = json!({
            "event": Self::STOP_EVENT,
            "event_version": 1,
            "reason": reason,
        });
        Self::write_event(event);
    }

    fn write_event(mut event: serde_json::Value) {
        event.sort_all_objects();
        let line = serde_json::to_string(&event).unwrap_or_default();
        let stderr = std::io::stderr();
        let mut lock = stderr.lock();
        let _written = writeln!(lock, "{line}");
        let _flushed = lock.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::RestartLog;
    use std::time::Duration;

    #[test]
    fn the_restart_delays_grow_to_ten_seconds_and_stay_there() {
        let delays: Vec<Duration> = (1..=7).map(RestartLog::delay).collect();
        let expected: Vec<Duration> = [500, 1_000, 2_000, 4_000, 10_000, 10_000, 10_000]
            .into_iter()
            .map(Duration::from_millis)
            .collect();
        assert_eq!(delays, expected);
    }
}
