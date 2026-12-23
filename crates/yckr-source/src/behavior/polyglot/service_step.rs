use super::Type;
use super::service_argument::ServiceArgument;

pub(super) struct ServiceStep {
    pub(super) service: Type,
    pub(super) arguments: Vec<ServiceArgument>,
}

impl ServiceStep {
    const LOCAL: &'static str = "built";

    pub(super) fn local(position: usize) -> String {
        format!("{}{}", Self::LOCAL, position + 1)
    }

    pub(super) fn values(&self, fake: impl Fn(&str) -> String) -> String {
        self.arguments
            .iter()
            .map(|argument| argument.value(&fake))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub(super) fn written(
        steps: &[Self],
        local: impl Fn(&str, &Self) -> String,
        last: impl Fn(&Self) -> String,
    ) -> String {
        steps
            .split_last()
            .map_or_else(String::new, |(target, needed)| {
                let locals: String = needed
                    .iter()
                    .enumerate()
                    .map(|(position, step)| local(&Self::local(position), step))
                    .collect();
                format!("{locals}{}", last(target))
            })
    }
}
