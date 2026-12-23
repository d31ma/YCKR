use super::service_classes::ServiceClasses;
use super::service_step::ServiceStep;
use super::service_walk::ServiceWalk;
use super::typed_test_fakes::TypedTestFakes;
use super::{Module, Type};

pub(super) struct ServicePlanner<'a> {
    fakes: TypedTestFakes<'a>,
    classes: ServiceClasses,
    provider: fn(&str) -> Option<&str>,
    leaves_unknown: bool,
}

impl<'a> ServicePlanner<'a> {
    const QUALIFIERS: &'static str = "qualifiers";

    pub(super) fn new(
        module: &Module,
        fakes: TypedTestFakes<'a>,
        provider: fn(&str) -> Option<&str>,
    ) -> Self {
        Self {
            fakes,
            classes: ServiceClasses::read(module),
            provider,
            leaves_unknown: false,
        }
    }

    pub(super) fn leaving_unknown(self) -> Self {
        Self {
            leaves_unknown: true,
            ..self
        }
    }

    pub(super) fn steps(&self, target: &Type) -> Result<Vec<ServiceStep>, String> {
        ServiceWalk::steps(self, target)
    }

    pub(super) fn fake(&self, target: &Type, field: &str) -> Result<(), String> {
        self.fakes.matching(target, field)
    }

    pub(super) fn needs(&self, target: &Type) -> Vec<String> {
        target
            .constructor
            .iter()
            .flatten()
            .filter(|field| self.considers(target, field))
            .cloned()
            .collect()
    }

    pub(super) fn service(&self, target: &Type, field: &str) -> Option<&Type> {
        let declared = target.fields.iter().find(|known| known.name == field)?;
        let kind = (self.provider)(&declared.type_source)?;
        let name = Self::qualifier(target, field).unwrap_or(kind);
        self.classes
            .find(name)
            .filter(|_| !self.fakes.declares(field))
    }

    fn considers(&self, target: &Type, field: &str) -> bool {
        [
            !self.leaves_unknown,
            self.fake(target, field).is_ok(),
            self.service(target, field).is_some(),
        ]
        .contains(&true)
    }

    fn qualifier<'t>(target: &'t Type, field: &str) -> Option<&'t str> {
        target.policies.get(Self::QUALIFIERS)?.get(field)?.as_str()
    }
}
