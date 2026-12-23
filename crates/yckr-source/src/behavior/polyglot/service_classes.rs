use super::plain_constructor::PlainConstructor;
use super::test_clients::TestClients;
use super::{Input, Module, Type};
use std::path::Path;

pub(super) struct ServiceClasses {
    services: Vec<Type>,
}

impl ServiceClasses {
    pub(super) fn read(module: &Module) -> Self {
        let mask = yckr_core::lexical::code_mask(&module.language, &module.source);
        let input = Input {
            path: Path::new(""),
            source: &module.source,
            code: super::visible_code(&module.source, mask.code),
        };
        let plain = PlainConstructor::new(&input, &module.language);
        let services = module
            .types
            .iter()
            .filter(|declared| Self::is_service(declared))
            .cloned()
            .chain(Self::unmarked(module, &input))
            .filter_map(|declared| plain.service(declared))
            .collect();
        Self { services }
    }

    pub(super) fn find(&self, name: &str) -> Option<&Type> {
        self.services.iter().find(|service| service.name == name)
    }

    fn unmarked(module: &Module, input: &Input<'_>) -> Vec<Type> {
        super::declarations_with_runtime(input, &module.language, true)
            .unwrap_or_default()
            .into_iter()
            .filter(|declared| !declared.declared)
            .filter(|declared| !module.types.iter().any(|known| known.name == declared.name))
            .collect()
    }

    fn is_service(declared: &Type) -> bool {
        [
            declared.declared,
            declared.configuration,
            super::super::testing::polyglot_unit(declared).is_some(),
            TestClients::sends_requests(declared),
        ] == [false; 4]
    }
}
