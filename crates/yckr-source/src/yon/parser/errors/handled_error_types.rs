use super::super::Input;
use super::ErrorRules;
use crate::Failure;
use std::collections::BTreeMap;
use yckr_core::failure::{diagnostic, source_span};
use yckr_core::plan::ErrorMethod;

pub(super) struct HandledErrorTypes {
    owners: BTreeMap<String, String>,
}

impl HandledErrorTypes {
    const CODE: u16 = 2016;

    const PHP: &'static str = "php";

    const HINT: &'static str = "One @HandlesError method may list several error types, such as @HandlesError(OrderNotFound, OrderConflict). Name each error type once in an @ErrorHandler class: remove the repeated name from the list or from the other method";

    pub(super) fn new() -> Self {
        Self {
            owners: BTreeMap::new(),
        }
    }

    pub(super) fn add(
        &mut self,
        input: &Input<'_>,
        start: usize,
        method: &ErrorMethod,
    ) -> Result<(), Failure> {
        let key = Self::key(input.extension, &method.error_type);
        let previous = self.owners.insert(key, method.owner.clone());
        let repeated_in_class = previous.as_deref() == Some(method.owner.as_str());
        ErrorRules::require(!repeated_in_class, || {
            Self::repeated_in_class(input, start, method)
        })?;
        ErrorRules::require(previous.is_none(), || {
            Self::repeated_in_project(input, start, method)
        })
    }

    fn key(extension: &str, error_type: &str) -> String {
        if extension == Self::PHP {
            return error_type.trim_start_matches('\\').to_ascii_lowercase();
        }
        error_type.to_owned()
    }

    fn repeated_in_class(input: &Input<'_>, start: usize, method: &ErrorMethod) -> Failure {
        let message = format!(
            "{} handles {} more than once. Name each error type in only one @HandlesError method of the class, and only once in its list",
            method.owner, method.error_type
        );
        let end = (start + 1).min(input.source.len());
        let span = source_span(&input.path.to_string_lossy(), start, end);
        Failure::one(diagnostic(
            Failure::yckr_code(Self::CODE),
            message,
            Some(Self::HINT.to_owned()),
            span,
        ))
    }

    fn repeated_in_project(input: &Input<'_>, start: usize, method: &ErrorMethod) -> Failure {
        input.failure(
            start,
            format!(
                "Two @HandlesError methods handle {}. Each error type needs one handler in the project",
                method.error_type
            ),
        )
    }
}
