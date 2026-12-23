use super::super::testing::Unit;
use super::Type;

pub(super) struct TypedTestFakes<'a> {
    owner: &'a Type,
    unit: &'a Unit,
    normalize: fn(&str) -> &str,
}

impl<'a> TypedTestFakes<'a> {
    pub(super) fn new(owner: &'a Type, unit: &'a Unit, normalize: fn(&str) -> &str) -> Self {
        Self {
            owner,
            unit,
            normalize,
        }
    }

    pub(super) fn declares(&self, name: &str) -> bool {
        self.unit.mocks.iter().any(|field| field == name)
    }

    pub(super) fn matching(&self, target: &Type, name: &str) -> Result<(), String> {
        let expected = self.kind(target, name);
        let matches = [
            self.declares(name),
            expected.is_some(),
            expected == self.kind(self.owner, name),
        ] == [true; 3];
        matches.then_some(()).ok_or_else(|| {
            format!(
                "Test.construct needs a matching typed Fake named {name} for {}.",
                target.name
            )
        })
    }

    fn kind<'t>(&self, declared: &'t Type, name: &str) -> Option<&'t str> {
        declared
            .fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| (self.normalize)(&field.type_source))
    }
}
