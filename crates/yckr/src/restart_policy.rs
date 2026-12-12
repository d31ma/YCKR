use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub struct RestartPolicy {
    step: usize,
    crashes: VecDeque<Instant>,
}

impl RestartPolicy {
    pub const DELAYS_MS: [u64; 5] = [500, 1_000, 2_000, 4_000, 8_000];
    pub const WINDOW: Duration = Duration::from_secs(60);
    pub const MAX_CRASHES: usize = 5;
    pub const LONGEST_DELAY: Duration =
        Duration::from_millis(Self::DELAYS_MS[Self::DELAYS_MS.len() - 1]);

    pub fn new() -> Self {
        Self {
            step: 0,
            crashes: VecDeque::new(),
        }
    }

    pub fn after_crash(&mut self, now: Instant, ran_for: Duration) -> Option<Duration> {
        self.reset_after_a_long_run(ran_for);
        self.remember(now);
        self.delay_if_allowed()
    }

    fn reset_after_a_long_run(&mut self, ran_for: Duration) {
        if ran_for >= Self::WINDOW {
            self.step = 0;
        }
    }

    fn remember(&mut self, now: Instant) {
        self.crashes
            .retain(|crash| now.saturating_duration_since(*crash) < Self::WINDOW);
        self.crashes.push_back(now);
    }

    fn delay_if_allowed(&mut self) -> Option<Duration> {
        if self.crashes.len() >= Self::MAX_CRASHES {
            return None;
        }
        let index = self.step.min(Self::DELAYS_MS.len() - 1);
        self.step += 1;
        Some(Duration::from_millis(Self::DELAYS_MS[index]))
    }
}

#[cfg(test)]
mod tests {
    use super::RestartPolicy;
    use std::time::{Duration, Instant};

    const QUICK: Duration = Duration::from_secs(1);

    #[test]
    fn the_waits_grow_from_half_a_second() {
        let mut policy = RestartPolicy::new();
        let start = Instant::now();
        let first = policy.after_crash(start, QUICK);
        let second = policy.after_crash(start + Duration::from_secs(1), QUICK);
        let third = policy.after_crash(start + Duration::from_secs(2), QUICK);
        assert_eq!(first, Some(Duration::from_millis(500)));
        assert_eq!(second, Some(Duration::from_millis(1_000)));
        assert_eq!(third, Some(Duration::from_millis(2_000)));
    }

    #[test]
    fn the_fifth_crash_within_a_minute_gives_up() {
        let mut policy = RestartPolicy::new();
        let start = Instant::now();
        let waits: Vec<_> = (0..5)
            .map(|second| policy.after_crash(start + Duration::from_secs(second), QUICK))
            .collect();
        assert_eq!(waits[3], Some(Duration::from_millis(4_000)));
        assert_eq!(waits[4], None);
    }

    #[test]
    fn a_long_run_resets_the_wait() {
        let mut policy = RestartPolicy::new();
        let start = Instant::now();
        let _ = policy.after_crash(start, QUICK);
        let _ = policy.after_crash(start + Duration::from_secs(1), QUICK);
        let later = policy.after_crash(start + Duration::from_secs(120), RestartPolicy::WINDOW);
        assert_eq!(later, Some(Duration::from_millis(500)));
    }

    #[test]
    fn crashes_older_than_a_minute_do_not_count() {
        let mut policy = RestartPolicy::new();
        let start = Instant::now();
        let waits: Vec<_> = (0..5)
            .map(|step| policy.after_crash(start + Duration::from_secs(step * 20), QUICK))
            .collect();
        assert!(waits.iter().all(Option::is_some));
        assert_eq!(waits[4], Some(Duration::from_millis(8_000)));
    }
}
