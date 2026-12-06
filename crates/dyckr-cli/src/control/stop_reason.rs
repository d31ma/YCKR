use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    Shutdown(Duration),
    InputEnded,
}

impl StopReason {
    pub const INPUT_ENDED_EXIT: i32 = 3;
    const INPUT_ENDED_GRACE: Duration = Duration::from_secs(1);

    #[must_use]
    pub fn grace(self) -> Duration {
        Self::grace_of(self)
    }

    #[must_use]
    pub fn input_ended(self) -> bool {
        self == Self::InputEnded
    }

    fn grace_of(reason: Self) -> Duration {
        match reason {
            Self::Shutdown(grace) => grace,
            Self::InputEnded => Self::INPUT_ENDED_GRACE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StopReason;
    use std::time::Duration;

    #[test]
    fn a_shutdown_keeps_its_own_grace() {
        let reason = StopReason::Shutdown(Duration::from_millis(2_500));
        assert_eq!(reason.grace(), Duration::from_millis(2_500));
        assert!(!reason.input_ended());
    }

    #[test]
    fn the_end_of_input_has_a_one_second_grace_and_exit_code_three() {
        assert_eq!(StopReason::InputEnded.grace(), Duration::from_secs(1));
        assert!(StopReason::InputEnded.input_ended());
        assert_eq!(StopReason::INPUT_ENDED_EXIT, 3);
    }
}
