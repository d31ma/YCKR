#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RestRefusal {
    pub route: String,
    pub parameter: String,
    pub reason: &'static str,
}

impl RestRefusal {
    #[must_use]
    pub fn message(&self) -> String {
        format!("The path value '{}' {}.", self.parameter, self.reason)
    }
}
