pub(super) struct ServiceArgument {
    pub(super) field: String,
    pub(super) built: Option<usize>,
}

impl ServiceArgument {
    pub(super) fn value(&self, fake: impl FnOnce(&str) -> String) -> String {
        self.built.map_or_else(
            || fake(&self.field),
            super::service_step::ServiceStep::local,
        )
    }
}
