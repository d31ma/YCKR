use super::Type;
use super::service_argument::ServiceArgument;
use super::service_planner::ServicePlanner;
use super::service_step::ServiceStep;

pub(super) struct ServiceWalk<'a> {
    planner: &'a ServicePlanner<'a>,
    open: Vec<String>,
    steps: Vec<ServiceStep>,
}

impl<'a> ServiceWalk<'a> {
    pub(super) fn steps(
        planner: &'a ServicePlanner<'a>,
        target: &Type,
    ) -> Result<Vec<ServiceStep>, String> {
        let mut walk = Self {
            planner,
            open: Vec::new(),
            steps: Vec::new(),
        };
        walk.build(target)?;
        Ok(walk.steps)
    }

    fn build(&mut self, service: &Type) -> Result<usize, String> {
        self.open.push(service.name.clone());
        let arguments = self
            .planner
            .needs(service)
            .into_iter()
            .map(|field| self.argument(service, field))
            .collect::<Result<Vec<_>, String>>()?;
        self.open.pop();
        self.steps.push(ServiceStep {
            service: service.clone(),
            arguments,
        });
        Ok(self.steps.len() - 1)
    }

    fn argument(&mut self, service: &Type, field: String) -> Result<ServiceArgument, String> {
        let built = match self.planner.fake(service, &field) {
            Ok(()) => None,
            Err(refusal) => Some(self.built(service, &field, refusal)?),
        };
        Ok(ServiceArgument { field, built })
    }

    fn built(&mut self, service: &Type, field: &str, refusal: String) -> Result<usize, String> {
        let provider = self.planner.service(service, field).ok_or(refusal)?;
        self.refuse_circle(&provider.name)?;
        let known = self
            .steps
            .iter()
            .position(|step| step.service.name == provider.name);
        known.map_or_else(|| self.build(provider), Ok)
    }

    fn refuse_circle(&self, provider: &str) -> Result<(), String> {
        self.open
            .iter()
            .position(|name| name == provider)
            .map_or(Ok(()), |start| Err(self.circle(start)))
    }

    fn circle(&self, start: usize) -> String {
        let names = &self.open[start..];
        let needs = names
            .iter()
            .zip(names.iter().cycle().skip(1))
            .map(|(name, needed)| format!("{name} needs {needed}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "Test.construct cannot build {}: {needs}. Declare one as a Fake.",
            self.open[0]
        )
    }
}
