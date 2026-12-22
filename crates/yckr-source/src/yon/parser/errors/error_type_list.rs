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

    const NO_MARK: &'static str = "";

    const MARKS: [(&'static str, &'static str); 2] = [("go", "*"), ("rs", "&")];

    const CLASS_LITERALS: [&'static str; 2] = ["::class", ".class"];

    const PHP: &'static str = "php";

    const MARK_NEEDED: &'static str = "@HandlesError lists bare error type names. Go may put one * mark before a name, Rust one & mark, and the other languages no mark at all";

    const CLASS_LITERAL_NEEDED: &'static str = "@HandlesError lists bare error type names: write OrderNotFound, not OrderNotFound::class or OrderNotFound.class";

    const SINGLE_FORM: &'static str =
        "Or write @HandlesError alone and declare the one error type on the first parameter";

    const NO_LIST: &'static str = "This language does not take a list of error types yet. Write @HandlesError alone and declare the one error type on the first parameter";

    const NAME_NEEDED: &'static str = "@HandlesError lists error type names, such as @HandlesError(OrderNotFound, OrderConflict). Write each name without quotes, separate the names with commas, and name only error classes or types. Or write @HandlesError alone and declare the one error type on the first parameter";

    const ROOT_NEEDED: &'static str = "With a list of error types, the first parameter of @HandlesError takes the root error type of the language, so that every listed error fits it. Declare it as";

    const NO_ROOTS: &'static [&'static str] = &[];

    const ROOT_JOINER: &'static str = " or ";

    const ROOTS: [(&'static str, &'static [&'static str]); 11] = [
        ("js", &["Error"]),
        ("ts", &["Error"]),
        ("py", &["Exception", "BaseException"]),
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
                "java.lang.Exception",
                "java.lang.Throwable",
            ],
        ),
        ("cs", &["Exception", "System.Exception"]),
        ("dart", &["Exception", "Object"]),
        (
            "rs",
            &[
                "&dyn std::error::Error",
                "&(dyn std::error::Error + 'static)",
                "&dyn Error",
                "&(dyn Error + 'static)",
                "&(dyn std::error::Error + Send + Sync)",
                "&(dyn std::error::Error + Send + Sync + 'static)",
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
        let compact = Self::compact(extension, declared);
        let roots: Vec<String> = Self::roots(extension)
            .iter()
            .map(|root| Self::compact(extension, root))
            .collect();
        roots.contains(&compact)
    }

    pub(super) fn root_needed(extension: &str) -> String {
        let roots = Self::roots(extension);
        Self::root_message(roots)
    }

    fn root_message(roots: &[&str]) -> String {
        if roots.is_empty() {
            return Self::NO_LIST.to_owned();
        }
        let joined = roots.join(Self::ROOT_JOINER);
        format!("{} {joined}. {}", Self::ROOT_NEEDED, Self::SINGLE_FORM)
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
        let mark = &name[..name.len() - bare.len()];
        ErrorRules::require(Self::is_allowed_mark(input.extension, mark), || {
            input.failure(start, Self::MARK_NEEDED)
        })?;
        ErrorRules::require(!Self::is_class_literal(bare), || {
            input.failure(start, Self::CLASS_LITERAL_NEEDED)
        })?;
        ErrorRules::require(ErrorRules::is_error_type(bare), || {
            input.failure(start, Self::NAME_NEEDED)
        })?;
        Ok(Self::stored_name(input.extension, name))
    }

    fn is_allowed_mark(extension: &str, mark: &str) -> bool {
        let allowed = Self::MARKS
            .iter()
            .find(|(language, _)| *language == extension)
            .map_or(Self::NO_MARK, |(_, allowed)| *allowed);
        [Self::NO_MARK, allowed].contains(&mark)
    }

    fn is_class_literal(bare: &str) -> bool {
        Self::CLASS_LITERALS
            .iter()
            .any(|literal| bare.ends_with(literal))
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

    fn compact(extension: &str, text: &str) -> String {
        let compact: String = text.split_whitespace().collect();
        if extension != Self::PHP {
            return compact;
        }
        compact.to_ascii_lowercase()
    }
}
