pub(crate) struct ContinuousIntegration;

impl ContinuousIntegration {
    const VARIABLE: &'static str = "CI";
    const NO_VALUES: [&'static str; 3] = ["", "0", "false"];

    pub(crate) fn is_set() -> bool {
        std::env::var(Self::VARIABLE).is_ok_and(|value| Self::means_yes(&value))
    }

    pub(crate) fn means_yes(value: &str) -> bool {
        !Self::NO_VALUES.contains(&value.to_ascii_lowercase().as_str())
    }
}
