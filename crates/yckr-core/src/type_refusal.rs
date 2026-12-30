use crate::type_place::TypePlace;
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypeRefusal {
    pub message: String,
    pub place: Box<TypePlace>,
}

impl From<String> for TypeRefusal {
    fn from(message: String) -> Self {
        Self {
            message,
            place: Box::default(),
        }
    }
}

impl fmt::Display for TypeRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for TypeRefusal {}
