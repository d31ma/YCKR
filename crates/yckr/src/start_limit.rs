use std::ops::RangeInclusive;
use std::time::Duration;

use yckr_contracts::LauncherFlags;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartLimit {
    seconds: u64,
}

impl StartLimit {
    const DEFAULT_SECONDS: u64 = 60;
    const ALLOWED_SECONDS: RangeInclusive<u64> = 1..=3_600;

    pub fn from_flag(value: Option<&str>) -> Result<Self, String> {
        value.map_or_else(|| Ok(Self::default()), Self::parse)
    }

    pub fn duration(self) -> Duration {
        Duration::from_secs(self.seconds)
    }

    pub fn no_hello(self) -> String {
        format!(
            "the product did not say hello on its control link within {} s. The first start from a slow disk can take longer: start again, or give it more time with {} <seconds>",
            self.seconds,
            LauncherFlags::START_LIMIT
        )
    }

    fn parse(value: &str) -> Result<Self, String> {
        value
            .parse()
            .ok()
            .filter(|seconds| Self::ALLOWED_SECONDS.contains(seconds))
            .map(|seconds| Self { seconds })
            .ok_or_else(Self::refusal)
    }

    fn refusal() -> String {
        format!(
            "{} needs a whole number of seconds from {} to {}",
            LauncherFlags::START_LIMIT,
            Self::ALLOWED_SECONDS.start(),
            Self::ALLOWED_SECONDS.end()
        )
    }
}

impl Default for StartLimit {
    fn default() -> Self {
        Self {
            seconds: Self::DEFAULT_SECONDS,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::StartLimit;

    #[test]
    fn no_flag_gives_one_minute() {
        let limit = StartLimit::from_flag(None).expect("the default");
        assert_eq!(limit.duration(), Duration::from_mins(1));
    }

    #[test]
    fn the_flag_gives_its_seconds() {
        let limit = StartLimit::from_flag(Some("300")).expect("a limit");
        assert_eq!(limit.duration(), Duration::from_mins(5));
    }

    #[test]
    fn a_value_outside_the_range_is_refused() {
        for value in ["0", "3601", "-1", "1.5", "soon", ""] {
            assert!(StartLimit::from_flag(Some(value)).is_err(), "{value}");
        }
    }

    #[test]
    fn the_message_names_the_limit_and_the_flag() {
        let message = StartLimit::default().no_hello();
        assert!(message.contains("within 60 s"), "{message}");
        assert!(message.contains("--start-limit <seconds>"), "{message}");
    }
}
