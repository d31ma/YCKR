use super::super::{Declaration, Input};
use super::ErrorRules;
use crate::Failure;

pub(super) struct ErrorTypeList;

impl ErrorTypeList {
    const MARKER: &'static str = "handleserror";

    const SEPARATOR: char = ',';

    const RUST: &'static str = "rs";

    const BORROW: &'static str = "&";

    const POINTERS: [char; 2] = ['&', '*'];

    const NAME_NEEDED: &'static str = "@HandlesError lists error type names, such as @HandlesError(OrderNotFound, OrderConflict). Write each name without quotes, separate the names with commas, and name only error classes or types. Or write @HandlesError alone and declare the one error type on the first parameter";

    const ROOT_NEEDED: &'static str = "With a list of error types, the first parameter of @HandlesError takes the root error type of the language, so that every listed error fits it. Declare it as";

    const NO_ROOTS: &'static [&'static str] = &[];

    const ROOT_JOINER: &'static str = " or ";

    const ROOTS: [(&'static str, &'static [&'static str]); 11] = [
        ("js", &["Error"]),
        ("ts", &["Error"]),
        ("py", &["Exception"]),
        ("rb", &["StandardError", "Exception"]),
        (
            "php",
            &["Throwable", "\\Throwable", "Exception", "\\Exception"],
        ),
        (
            "java",
            &[
                "Exception",
                "Throwable",
                "java.lang.Exception",
                "java.lang.Throwable",
            ],
        ),
        (
            "kt",
            &[
                "Exception",
                "Throwable",
                "kotlin.Exception",
                "kotlin.Throwable",
            ],
        ),
        ("cs", &["Exception", "System.Exception"]),
        ("dart", &["Exception"]),
        (
            "rs",
            &[
                "&dyn std::error::Error",
                "&(dyn std::error::Error + 'static)",
                "&dyn Error",
            ],
        ),
        ("go", &["error"]),
    ];

    pub(super) fn read(
        input: &Input<'_>,
        declaration: &Declaration,
    ) -> Result<Vec<String>, Failure> {
        let arguments = Self::arguments(declaration);
        Self::names(arguments)
            .into_iter()
            .map(|name| Self::checked_name(input, declaration.start, name))
            .collect()
    }

    pub(super) fn is_root(extension: &str, declared: &str) -> bool {
        let compact = Self::compact(declared);
        Self::roots(extension)
            .iter()
            .any(|root| Self::compact(root) == compact)
    }

    pub(super) fn root_needed(extension: &str) -> String {
        let roots = Self::roots(extension).join(Self::ROOT_JOINER);
        format!("{} {roots}", Self::ROOT_NEEDED)
    }

    fn arguments(declaration: &Declaration) -> &str {
        declaration
            .annotations
            .iter()
            .find(|marker| marker.name == Self::MARKER)
            .map_or("", |marker| marker.arguments.trim())
    }

    fn names(arguments: &str) -> Vec<&str> {
        if arguments.is_empty() {
            return Vec::new();
        }
        arguments.split(Self::SEPARATOR).map(str::trim).collect()
    }

    fn checked_name(input: &Input<'_>, start: usize, name: &str) -> Result<String, Failure> {
        let bare = name.trim_start_matches(Self::POINTERS);
        ErrorRules::require(ErrorRules::is_error_type(bare), || {
            input.failure(start, Self::NAME_NEEDED)
        })?;
        Ok(Self::stored_name(input.extension, name))
    }

    fn stored_name(extension: &str, name: &str) -> String {
        let needs_borrow = extension == Self::RUST && !name.starts_with(Self::BORROW);
        if !needs_borrow {
            return name.to_owned();
        }
        format!("{}{name}", Self::BORROW)
    }

    fn roots(extension: &str) -> &'static [&'static str] {
        Self::ROOTS
            .iter()
            .find(|(language, _)| *language == extension)
            .map_or(Self::NO_ROOTS, |(_, roots)| *roots)
    }

    fn compact(text: &str) -> String {
        text.split_whitespace().collect()
    }
}
