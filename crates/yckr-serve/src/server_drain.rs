use std::time::Duration;
use tokio::task::JoinError;

pub struct ServerDrain;

impl ServerDrain {
    pub const SHUTDOWN: Duration = Duration::from_secs(3);
    pub const SETTLE: Duration = Duration::from_secs(1);
    pub const DEFAULT_GRACE_SECONDS: u64 = 10;
    pub const LONGEST_GRACE_SECONDS: u64 = 300;

    #[must_use]
    pub fn drain_grace(configured_seconds: Option<u64>) -> Duration {
        Duration::from_secs(Self::bounded_seconds(configured_seconds))
    }

    pub fn report_task(kind: &str, result: Result<(), JoinError>) {
        if let Err(error) = result
            && !error.is_cancelled()
        {
            eprintln!("Development {kind} task failed: {error}");
        }
    }

    fn bounded_seconds(configured_seconds: Option<u64>) -> u64 {
        configured_seconds.map_or(Self::DEFAULT_GRACE_SECONDS, |seconds| {
            seconds.min(Self::LONGEST_GRACE_SECONDS)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ServerDrain;
    use std::time::Duration;

    #[test]
    fn the_grace_defaults_to_ten_seconds() {
        assert_eq!(
            ServerDrain::drain_grace(None),
            Duration::from_secs(ServerDrain::DEFAULT_GRACE_SECONDS)
        );
    }

    #[test]
    fn a_configured_grace_is_used() {
        assert_eq!(ServerDrain::drain_grace(Some(2)), Duration::from_secs(2));
    }

    #[test]
    fn a_zero_grace_stops_at_once() {
        assert_eq!(ServerDrain::drain_grace(Some(0)), Duration::ZERO);
    }

    #[test]
    fn a_long_grace_stops_at_five_minutes() {
        assert_eq!(
            ServerDrain::drain_grace(Some(9_000)),
            Duration::from_secs(ServerDrain::LONGEST_GRACE_SECONDS)
        );
    }
}
