use crate::type_owner::TypeOwner;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TypePlace {
    pub owner: TypeOwner,
    pub model_file: Option<String>,
    pub name: String,
    pub member: String,
    pub written: String,
}

impl TypePlace {
    #[must_use]
    pub fn method(name: &str, member: &str, written: &str) -> Self {
        Self {
            owner: TypeOwner::Method,
            model_file: None,
            name: name.to_owned(),
            member: member.to_owned(),
            written: written.to_owned(),
        }
    }

    #[must_use]
    pub fn model(model_file: Option<String>, name: &str, member: &str, written: &str) -> Self {
        Self {
            owner: TypeOwner::Model,
            model_file,
            ..Self::method(name, member, written)
        }
    }
}
