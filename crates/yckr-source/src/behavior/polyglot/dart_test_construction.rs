use super::super::testing::Unit;
use super::service_planner::ServicePlanner;
use super::service_step::ServiceStep;
use super::string_literal::StringLiteral;
use super::test_clients::TestClients;
use super::typed_test_fakes::TypedTestFakes;
use super::{Module, Type};

#[cfg(test)]
mod tests;

pub(super) struct DartTestConstruction<'a> {
    module: &'a Module,
    owner: &'a Type,
    unit: &'a Unit,
}

impl<'a> DartTestConstruction<'a> {
    pub(super) fn members(module: &'a Module, owner: &'a Type, unit: &'a Unit) -> String {
        Self {
            module,
            owner,
            unit,
        }
        .source()
    }

    fn source(&self) -> String {
        format!(
            "\n  T construct<T>(Type type) {{\n\
             \x20   if (behaviors == null) throw StateError('Test.construct needs an active test setup.');\n\
             \x20   if (type != T) throw ArgumentError('Test.construct needs a target matching its type argument.');\n\
             {}\
             \x20   throw ArgumentError('Test.construct needs a class with a declared Needs constructor.');\n\
             \x20 }}\n\
             \x20 T _tachyonAssignedFake<T>(T? value, String message) {{\n\
             \x20   if (value == null) throw StateError(message);\n\
             \x20   return value;\n\
             \x20 }}\n",
            self.cases()
        )
    }

    fn cases(&self) -> String {
        let fakes = TypedTestFakes::new(self.owner, self.unit, Self::kind);
        let planner = ServicePlanner::new(self.module, fakes, |kind| Some(Self::kind(kind)));
        self.module
            .types
            .iter()
            .filter(|target| target.constructor.is_some())
            .map(|target| self.factory(target, &planner))
            .collect()
    }

    fn factory(&self, target: &Type, planner: &ServicePlanner<'_>) -> String {
        let action = planner.steps(target).map_or_else(
            |message| format!("throw StateError({});", StringLiteral::DART.of(&message)),
            |steps| self.creation(&steps),
        );
        format!("    if (type == {}) {{ {action} }}\n", target.name)
    }

    fn creation(&self, steps: &[ServiceStep]) -> String {
        ServiceStep::written(
            steps,
            |local, step| format!("final {local} = {};\n", self.created(step)),
            |step| format!("return {} as T;", self.created(step)),
        )
    }

    fn created(&self, step: &ServiceStep) -> String {
        let values = step.values(|name| self.fake(&step.service, name));
        format!("{}({values})", step.service.name)
    }

    fn fake(&self, target: &Type, name: &str) -> String {
        self.client_of(target, name).map_or_else(
            || Self::assigned(name),
            |client| Self::defaulted(name, &client),
        )
    }

    fn client_of(&self, target: &Type, name: &str) -> Option<String> {
        target
            .fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| Self::kind(&field.type_source).to_owned())
            .filter(|client| TestClients::is_client(self.module, client))
    }

    fn defaulted(name: &str, client: &str) -> String {
        format!("this.{name} ?? {client}(behaviors!)")
    }

    fn assigned(name: &str) -> String {
        let message = StringLiteral::DART.of(&format!(
            "Test.construct needs an assigned Fake named {name}."
        ));
        format!("_tachyonAssignedFake(this.{name}, {message})")
    }

    fn kind(source: &str) -> &str {
        source.trim().trim_end_matches('?')
    }
}
