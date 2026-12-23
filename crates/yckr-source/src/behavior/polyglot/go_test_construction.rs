use super::super::testing::Unit;
use super::service_planner::ServicePlanner;
use super::service_step::ServiceStep;
use super::test_clients::TestClients;
use super::typed_test_fakes::TypedTestFakes;
use super::{Field, Module, Type};

pub(super) struct GoTestConstruction<'a> {
    module: &'a Module,
    owner: &'a Type,
    unit: &'a Unit,
}

impl<'a> GoTestConstruction<'a> {
    const RECEIVER: &'static str = "__tachyon_receiver";
    const SERVICE: &'static str = "service";
    const POINTER: char = '*';

    pub(super) fn members(module: &'a Module, owner: &'a Type, unit: &'a Unit) -> String {
        let construction = Self {
            module,
            owner,
            unit,
        };
        let fakes = TypedTestFakes::new(owner, unit, str::trim);
        let planner = ServicePlanner::new(module, fakes, Self::pointed).leaving_unknown();
        let cases = module
            .types
            .iter()
            .filter(|target| construction.constructible(target))
            .map(|target| construction.case(target, &planner))
            .collect::<String>();
        if cases.is_empty() {
            return String::new();
        }
        construction.method(&cases)
    }

    fn method(&self, cases: &str) -> String {
        format!(
            "\nfunc ({} *{}) construct(target any) {{\n\tswitch service := target.(type) {{{cases}\n\t}}\n}}\n",
            Self::RECEIVER,
            self.owner.name
        )
    }

    fn constructible(&self, target: &Type) -> bool {
        [
            !target.declared,
            target.name != self.owner.name,
            !TestClients::sends_requests(target),
        ] == [true; 3]
    }

    fn pointed(kind: &str) -> Option<&str> {
        kind.trim().strip_prefix(Self::POINTER)
    }

    fn case(&self, target: &Type, planner: &ServicePlanner<'_>) -> String {
        let needed = planner.steps(target).map_or_else(
            |message| Self::refusals(target, planner, &message),
            |steps| self.services(&steps),
        );
        format!(
            "\n\tcase *{}:\n\t\t_ = {}{}{needed}",
            target.name,
            Self::SERVICE,
            self.assignments(Self::SERVICE, target)
        )
    }

    fn assignments(&self, variable: &str, target: &Type) -> String {
        target
            .fields
            .iter()
            .filter(|field| self.faked(field))
            .map(|field| self.assignment(variable, field))
            .collect()
    }

    fn services(&self, steps: &[ServiceStep]) -> String {
        ServiceStep::written(
            steps,
            |local, step| {
                format!(
                    "\n\t\t{local} := &{}{{}}{}{}",
                    step.service.name,
                    self.assignments(local, &step.service),
                    Self::built_fields(local, step)
                )
            },
            |step| Self::built_fields(Self::SERVICE, step),
        )
    }

    fn built_fields(variable: &str, step: &ServiceStep) -> String {
        step.arguments
            .iter()
            .filter_map(|argument| Some((&argument.field, ServiceStep::local(argument.built?))))
            .map(|(field, built)| {
                Self::when_empty(variable, field, &format!("{variable}.{field} = {built}"))
            })
            .collect()
    }

    fn refusals(target: &Type, planner: &ServicePlanner<'_>, message: &str) -> String {
        target
            .constructor
            .iter()
            .flatten()
            .filter(|field| planner.service(target, field).is_some())
            .map(|field| Self::when_empty(Self::SERVICE, field, &format!("panic({message:?})")))
            .collect()
    }

    fn when_empty(variable: &str, field: &str, action: &str) -> String {
        format!("\n\t\tif {variable}.{field} == nil {{\n\t\t\t{action}\n\t\t}}")
    }

    fn faked(&self, field: &Field) -> bool {
        let fake = self
            .owner
            .fields
            .iter()
            .find(|candidate| candidate.name == field.name)
            .map(|candidate| candidate.type_source.trim());
        [
            self.unit.mocks.contains(&field.name),
            fake == Some(field.type_source.trim()),
        ] == [true, true]
    }

    fn assignment(&self, variable: &str, field: &Field) -> String {
        let name = &field.name;
        let receiver = Self::RECEIVER;
        let client = Self::pointed(&field.type_source)
            .filter(|client| TestClients::is_client(self.module, client))
            .map(|client| {
                let created = format!("{variable}.{name} = New{client}With({receiver}.behaviors)");
                Self::when_empty(variable, name, &created)
            })
            .unwrap_or_default();
        format!("\n\t\t{variable}.{name} = {receiver}.{name}{client}")
    }
}
