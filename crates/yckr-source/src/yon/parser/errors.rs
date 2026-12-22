use super::routes::{ReturnType, RouteMarker};
use super::{
    Annotation, Declaration, Input, ManagedType, method_body, method_owner, method_signature,
};
use crate::Failure;
use crate::yon::built_in_error::BuiltInError;
use error_type_list::ErrorTypeList;
use handled_error_types::HandledErrorTypes;
use std::collections::BTreeSet;
use yckr_core::plan::{ErrorMethod, Role};

mod error_type_list;
mod handled_error_types;

pub(super) fn is_method(declaration: &Declaration) -> bool {
    declaration
        .annotations
        .iter()
        .any(|marker| marker.name == "handleserror")
}

pub(super) fn read(
    input: &Input<'_>,
    declarations: &[Declaration],
    types: &[ManagedType],
) -> Result<Vec<ErrorMethod>, Failure> {
    let mut handled = HandledErrorTypes::new();
    let methods = declarations
        .iter()
        .filter(|declaration| is_method(declaration))
        .map(|declaration| ErrorRules::read_unique_methods(input, declaration, types, &mut handled))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    types
        .iter()
        .try_for_each(|managed| ErrorRules::require_handler_method(input, managed, &methods))?;
    Ok(methods)
}

struct ErrorRules;

impl ErrorRules {
    const NOT_ERROR_TYPES: [&'static str; 20] = [
        "any",
        "unknown",
        "object",
        "Object",
        "Any",
        "Any?",
        "dynamic",
        "mixed",
        "interface{}",
        "string",
        "String",
        "str",
        "int",
        "bool",
        "boolean",
        "number",
        "i64",
        "u64",
        "void",
        "Unit",
    ];

    const TYPE_NAME_PUNCTUATION: [u8; 4] = *b"_.:\\";

    const RECEIVERS: [(&'static str, &'static str); 2] = [("py", "self"), ("rs", "&self")];

    const DEFAULT_STATUS: u16 = 500;

    const TYPE_NEEDED: &'static str = "@HandlesError needs one error type on its first parameter, such as OrderNotFound error. The type must be a native error class or type. any, Object, unions and plain values are refused";

    const JSDOC_TYPE_NEEDED: &'static str = "@HandlesError needs one error type for its first parameter. Add @param {OrderNotFound} error to the method's JSDoc. The type must be an Error class";

    const YARD_TYPE_NEEDED: &'static str = "#[HandlesError] needs one error type for its first parameter. Add `# @param error [OrderNotFound]` to the method's YARD comment. The type must be a StandardError class";

    const STATIC_METHOD: &'static str =
        "@HandlesError goes on an instance method. Remove static from the method";

    const STREAMING: &'static str = "@HandlesError returns one response and cannot stream";

    fn require(condition: bool, refusal: impl FnOnce() -> Failure) -> Result<(), Failure> {
        condition.then_some(()).ok_or_else(refusal)
    }

    fn read_unique_methods(
        input: &Input<'_>,
        declaration: &Declaration,
        types: &[ManagedType],
        handled: &mut HandledErrorTypes,
    ) -> Result<Vec<ErrorMethod>, Failure> {
        let methods = Self::read_methods(input, declaration, types)?;
        methods
            .iter()
            .try_for_each(|method| handled.add(input, declaration.start, method))?;
        Ok(methods)
    }

    fn require_handler_method(
        input: &Input<'_>,
        managed: &ManagedType,
        methods: &[ErrorMethod],
    ) -> Result<(), Failure> {
        let lacks_method = managed.provider.role == Role::ErrorHandler
            && !Self::has_method_for(methods, &managed.provider.name);
        Self::require(!lacks_method, || {
            input.failure(
                managed.declaration,
                "An @ErrorHandler class needs at least one @HandlesError instance method",
            )
        })
    }

    fn has_method_for(methods: &[ErrorMethod], owner: &str) -> bool {
        methods.iter().any(|method| method.owner == owner)
    }

    fn read_methods(
        input: &Input<'_>,
        declaration: &Declaration,
        types: &[ManagedType],
    ) -> Result<Vec<ErrorMethod>, Failure> {
        let start = declaration.start;
        let owner = method_owner(input, start, types)?;
        let on_error_handler = types
            .iter()
            .any(|managed| Self::is_error_handler_named(managed, owner));
        Self::require(on_error_handler, || {
            input.failure(
                start,
                "@HandlesError belongs on a method of an @ErrorHandler class",
            )
        })?;
        let status = Self::read_status(input, declaration)?;
        Self::refuse_static(input, start)?;
        let signature = method_signature(input, start)?;
        super::reject_python_static(input, start)?;
        let body = method_body(input, start, signature.end)?;
        Self::require(!signature.generator, || {
            input.failure(start, Self::STREAMING)
        })?;
        Self::require(!super::generator_body(input, &body, start), || {
            input.failure(start, Self::STREAMING)
        })?;
        let list = RouteMarker::parameter_list(input, start)?;
        let documentation = RouteMarker::documentation_before(input, declaration);
        let parameters = Self::read_parameters(input, &list, start)?;
        let php_request = [parameters.len() == 2, input.extension == "php"] == [true, true];
        Self::require(!php_request, || {
            input.failure(start, RouteMarker::PHP_REQUEST_ADVICE)
        })?;
        let declared = Self::declared_error_type(input.extension, &parameters[0], &documentation);
        let listed = ErrorTypeList::read(input, declaration)?;
        let error_types = Self::handled_types(input, declared, listed, start)?;
        let returns = Self::return_type(input, &list, start, &signature.name, &documentation);
        let template = ErrorMethod {
            owner: owner.to_owned(),
            method: signature.name,
            error_type: String::new(),
            takes_request: parameters.len() == 2,
            status,
            returns,
            documentation,
        };
        error_types
            .into_iter()
            .map(|error_type| Self::typed_method(input, declaration, &template, error_type))
            .collect()
    }

    fn typed_method(
        input: &Input<'_>,
        declaration: &Declaration,
        template: &ErrorMethod,
        error_type: String,
    ) -> Result<ErrorMethod, Failure> {
        let status = Self::built_in_status(input, declaration, &error_type, template.status)?;
        Ok(ErrorMethod {
            error_type,
            status,
            ..template.clone()
        })
    }

    fn handled_types(
        input: &Input<'_>,
        declared: String,
        listed: Vec<String>,
        start: usize,
    ) -> Result<Vec<String>, Failure> {
        if listed.is_empty() {
            return Self::error_type(input, declared, start).map(|error_type| vec![error_type]);
        }
        Self::listed_types(input, &declared, listed, start)
    }

    fn listed_types(
        input: &Input<'_>,
        declared: &str,
        listed: Vec<String>,
        start: usize,
    ) -> Result<Vec<String>, Failure> {
        Self::require(ErrorTypeList::is_root(input.extension, declared), || {
            input.failure(start, ErrorTypeList::root_needed(input.extension))
        })?;
        Ok(listed)
    }

    fn built_in_status(
        input: &Input<'_>,
        declaration: &Declaration,
        error_type: &str,
        status: u16,
    ) -> Result<u16, Failure> {
        BuiltInError::named(error_type).map_or(Ok(status), |built_in| {
            Self::fixed_status(input, declaration, built_in)
        })
    }

    fn fixed_status(
        input: &Input<'_>,
        declaration: &Declaration,
        built_in: BuiltInError,
    ) -> Result<u16, Failure> {
        let has_status = declaration
            .annotations
            .iter()
            .any(|marker| marker.name == "responsestatus");
        Self::require(!has_status, || {
            input.failure(declaration.start, format!(
                "{} is a built-in error and always answers {}. Remove @ResponseStatus from this @HandlesError method",
                built_in.name(),
                built_in.status()
            ))
        })?;
        Ok(built_in.status())
    }

    fn is_error_handler_named(managed: &ManagedType, owner: &str) -> bool {
        managed.provider.name == owner && managed.provider.role == Role::ErrorHandler
    }

    fn return_type(
        input: &Input<'_>,
        list: &std::ops::Range<usize>,
        start: usize,
        method: &str,
        documentation: &str,
    ) -> String {
        if input.extension == "rb" {
            yckr_core::yard::Yard::return_type(documentation)
        } else {
            ReturnType::read(input, start, list.start - 1, list.end + 1, method)
        }
    }

    fn read_status(input: &Input<'_>, declaration: &Declaration) -> Result<u16, Failure> {
        let mut seen = BTreeSet::new();
        declaration
            .annotations
            .iter()
            .try_fold(Self::DEFAULT_STATUS, |status, marker| {
                Self::require(seen.insert(marker.name.as_str()), || {
                    input.failure(marker.span.start, "Duplicate error handler annotation")
                })?;
                Self::status_after(input, marker, status)
            })
    }

    fn status_after(input: &Input<'_>, marker: &Annotation, status: u16) -> Result<u16, Failure> {
        match marker.name.as_str() {
            "handleserror" => Ok(status),
            "responsestatus" => Self::response_status(input, marker),
            _ => Err(input.failure(
                marker.span.start,
                "An @HandlesError method accepts only @HandlesError and @ResponseStatus",
            )),
        }
    }

    fn response_status(input: &Input<'_>, marker: &Annotation) -> Result<u16, Failure> {
        marker
            .arguments
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|value| (400..=599).contains(value))
            .ok_or_else(|| {
                input.failure(
                    marker.span.start,
                    "@ResponseStatus on @HandlesError takes an error status from 400 to 599",
                )
            })
    }

    fn read_parameters(
        input: &Input<'_>,
        list: &std::ops::Range<usize>,
        start: usize,
    ) -> Result<Vec<(String, String)>, Failure> {
        let mut pieces = super::parameters(input, &input.code[list.clone()], start)?;
        Self::remove_receiver(input, &mut pieces, start)?;
        Self::require((1..=2).contains(&pieces.len()), || {
            input.failure(
                start,
                "@HandlesError takes one typed error parameter and optionally the request",
            )
        })?;
        pieces
            .iter()
            .map(|piece| {
                RouteMarker::name_and_type(input.extension, piece)
                    .ok_or_else(|| input.failure(start, Self::type_needed(input.extension)))
            })
            .collect()
    }

    fn remove_receiver(
        input: &Input<'_>,
        pieces: &mut Vec<String>,
        start: usize,
    ) -> Result<(), Failure> {
        let Some(expected) = Self::receiver(input.extension) else {
            return Ok(());
        };
        Self::require(pieces.first().map(String::as_str) == Some(expected), || {
            input.failure(
                start,
                "@HandlesError is an instance method and needs self or &self first",
            )
        })?;
        pieces.remove(0);
        Ok(())
    }

    fn receiver(extension: &str) -> Option<&'static str> {
        Self::RECEIVERS
            .iter()
            .find(|(language, _)| *language == extension)
            .map(|(_, receiver)| *receiver)
    }

    fn type_needed(extension: &str) -> &'static str {
        match extension {
            "js" => Self::JSDOC_TYPE_NEEDED,
            "rb" => Self::YARD_TYPE_NEEDED,
            _ => Self::TYPE_NEEDED,
        }
    }

    fn refuse_static(input: &Input<'_>, start: usize) -> Result<(), Failure> {
        let rest = &input.code[start..];
        let before_parameters = rest.split('(').next().unwrap_or(rest);
        let is_static = super::words(before_parameters).any(|word| word == "static");
        Self::require(!is_static, || input.failure(start, Self::STATIC_METHOD))
    }

    fn error_type(input: &Input<'_>, value: String, start: usize) -> Result<String, Failure> {
        let bare = value.trim_start_matches(['&', '*']);
        Self::require(Self::is_error_type(bare), || {
            input.failure(start, Self::type_needed(input.extension))
        })?;
        Self::require(Self::is_borrowed_in_rust(input.extension, &value), || {
            input.failure(
                start,
                "Rust @HandlesError borrows its error: declare the first parameter as &ErrorType",
            )
        })?;
        Ok(value)
    }

    fn declared_error_type(
        extension: &str,
        parameter: &(String, String),
        documentation: &str,
    ) -> String {
        match extension {
            "js" => Self::documented_type(documentation, &parameter.0),
            "rb" => yckr_core::yard::Yard::parameter_type(documentation, &parameter.0),
            _ => parameter.1.trim().to_owned(),
        }
    }

    fn is_error_type(bare: &str) -> bool {
        Self::is_type_name(bare) && !Self::NOT_ERROR_TYPES.contains(&bare)
    }

    fn is_type_name(value: &str) -> bool {
        let only_type_bytes = value.bytes().all(Self::is_type_byte);
        [!value.is_empty(), only_type_bytes] == [true, true]
    }

    fn is_type_byte(byte: u8) -> bool {
        let punctuation = Self::TYPE_NAME_PUNCTUATION.contains(&byte);
        [byte.is_ascii_alphanumeric(), punctuation].contains(&true)
    }

    fn is_borrowed_in_rust(extension: &str, value: &str) -> bool {
        extension != "rs" || value.starts_with('&')
    }

    fn documented_type(documentation: &str, name: &str) -> String {
        documentation
            .match_indices("@param")
            .find_map(|(at, _)| Self::braced_type_for(&documentation[at + 6..], name))
            .unwrap_or_default()
    }

    fn braced_type_for(after_param: &str, name: &str) -> Option<String> {
        let rest = after_param.trim_start().strip_prefix('{')?;
        let (kind, after) = rest.split_once('}')?;
        let names_parameter = after.split_whitespace().next() == Some(name);
        names_parameter.then(|| kind.trim().to_owned())
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use std::path::Path;

    struct Sources;

    impl Sources {
        const CASES: [(&str, &str, &str); 10] = [
            (
                "js",
                "@RequestRoute\nclass OrdersController {\n@GetRoute\ngetOrder() {}\n}\n@ErrorHandler\nclass OrdersErrorHandler {\n/** @param {Error} error */\n@HandlesError\n@ResponseStatus(404)\nanswer(error) {}\n}\n",
                "Error",
            ),
            (
                "ts",
                "@RequestRoute\nclass OrdersController {\n@GetRoute\ngetOrder() {}\n}\n@ErrorHandler\nclass OrdersErrorHandler {\n@HandlesError\n@ResponseStatus(404)\nanswer(error: Error): string { return ''; }\n}\n",
                "Error",
            ),
            (
                "py",
                "@RequestRoute\nclass OrdersController:\n    @GetRoute\n    def get_order(self): return None\n@ErrorHandler\nclass OrdersErrorHandler:\n    @HandlesError\n    @ResponseStatus(404)\n    def answer(self, error: Exception) -> str: return ''\n",
                "Exception",
            ),
            (
                "java",
                "@RequestRoute\nclass OrdersController {\n@GetRoute\nObject getOrder() { return null; }\n}\n@ErrorHandler\nclass OrdersErrorHandler {\n@HandlesError\n@ResponseStatus(404)\nString answer(Exception error) { return \"\"; }\n}\n",
                "Exception",
            ),
            (
                "cs",
                "[RequestRoute]\nclass OrdersController {\n[GetRoute]\npublic object GetOrder() { return null; }\n}\n[ErrorHandler]\nclass OrdersErrorHandler {\n[HandlesError]\n[ResponseStatus(404)]\npublic string Answer(System.Exception error) { return \"\"; }\n}\n",
                "System.Exception",
            ),
            (
                "kt",
                "@RequestRoute\nclass OrdersController {\n@GetRoute\nfun getOrder(): Any? { return null }\n}\n@ErrorHandler\nclass OrdersErrorHandler {\n@HandlesError\n@ResponseStatus(404)\nfun answer(error: Exception): String { return \"\" }\n}\n",
                "Exception",
            ),
            (
                "php",
                "<?php\n#[RequestRoute]\nclass OrdersController {\n#[GetRoute]\nfunction getOrder() { return null; }\n}\n#[ErrorHandler]\nclass OrdersErrorHandler {\n#[HandlesError]\n#[ResponseStatus(404)]\nfunction answer(Throwable $error): string { return ''; }\n}\n",
                "Throwable",
            ),
            (
                "dart",
                "@RequestRoute\nclass OrdersController {\n@GetRoute\nObject? getOrder() { return null; }\n}\n@ErrorHandler\nclass OrdersErrorHandler {\n@HandlesError\n@ResponseStatus(404)\nString answer(Exception error) { return ''; }\n}\n",
                "Exception",
            ),
            (
                "rs",
                "#[RequestRoute]\nstruct OrdersController;\nimpl OrdersController {\n#[GetRoute]\nfn get_order(&self) -> String { String::new() }\n}\n#[ErrorHandler]\nstruct OrdersErrorHandler;\nimpl OrdersErrorHandler {\n#[HandlesError]\n#[ResponseStatus(404)]\nfn answer(&self, error: &std::io::Error) -> String { String::new() }\n}\n",
                "&std::io::Error",
            ),
            (
                "go",
                "package main\n// @RequestRoute\ntype OrdersController struct{}\n// @GetRoute\nfunc (controller *OrdersController) GetOrder() any { return nil }\n// @ErrorHandler\ntype OrdersErrorHandler struct{}\n// @HandlesError\n// @ResponseStatus(404)\nfunc (handler *OrdersErrorHandler) Answer(error error) string { return \"\" }\n",
                "error",
            ),
        ];
    }

    #[test]
    fn error_parameter_types_are_read_in_every_yon_language() {
        for (extension, source, expected) in Sources::CASES {
            let path = format!("server/controllers/OrdersController.{extension}");
            let source = source
                .replace(
                    "impl OrdersController {",
                    "impl OrdersController {\nfn new() -> Self { Self }\n",
                )
                .replace(
                    "impl OrdersErrorHandler {",
                    "impl OrdersErrorHandler {\nfn new() -> Self { Self }\n",
                );
            let parsed = super::super::parse(Path::new(&path), &source)
                .unwrap_or_else(|failure| panic!("{extension}: {failure}"))
                .expect("annotated plan");
            assert_eq!(parsed.plan.errors.len(), 1, "{extension}");
            let method = &parsed.plan.errors[0];
            assert_eq!(method.error_type, expected, "{extension}");
            assert_eq!(method.status, 404, "{extension}");
            assert!(!method.takes_request, "{extension}");
            assert!(!parsed.source.contains("HandlesError"), "{extension}");
        }
    }

    #[test]
    fn duplicate_types_across_error_handler_classes_are_refused() {
        let source = format!(
            "{}\n@ErrorHandler\nclass OtherErrorHandler {{\n@HandlesError\nanswer(error: Error) {{}}\n}}",
            Sources::CASES[1].1
        );
        let failure = super::super::parse(Path::new("OrdersController.ts"), &source)
            .err()
            .expect("duplicate type");
        assert!(
            failure
                .to_string()
                .contains("Each error type needs one handler")
        );
    }

    struct Refusals;

    impl Refusals {
        const MARKER_ROWS: [(&str, &str, &str); 6] = [
            ("ErrorHandler", "ControllerAdvice", "@ErrorHandler"),
            ("ErrorHandler", "RestControllerAdvice", "@ErrorHandler"),
            ("ErrorHandler", "ExceptionFilter", "@ErrorHandler"),
            ("ErrorHandler", "UseFilters", "@ErrorHandler"),
            ("HandlesError", "ExceptionHandler", "@HandlesError"),
            ("ErrorHandler", "Service", "@ErrorHandler class"),
        ];

        const TYPE_ROWS: [(&str, &str, &str, &str); 44] = [
            (
                "js",
                "/** @param {Error} error */\n",
                "",
                "@param {OrderNotFound} error",
            ),
            ("js", "{Error}", "{*}", "@param {OrderNotFound} error"),
            ("js", "{Error}", "{Object}", "@param {OrderNotFound} error"),
            ("ts", "error: Error", "error", "such as OrderNotFound error"),
            (
                "ts",
                "error: Error",
                "error: any",
                "such as OrderNotFound error",
            ),
            (
                "ts",
                "error: Error",
                "error: Error | TypeError",
                "such as OrderNotFound error",
            ),
            (
                "ts",
                "error: Error",
                "error: string",
                "such as OrderNotFound error",
            ),
            (
                "ts",
                "error: Error)",
                "error: Error, request: any, extra: any)",
                "takes one typed error parameter",
            ),
            (
                "ts",
                "answer(error: Error)",
                "answer()",
                "takes one typed error parameter",
            ),
            ("ts", "answer(", "static answer(", "instance method"),
            (
                "py",
                "error: Exception",
                "error",
                "such as OrderNotFound error",
            ),
            (
                "py",
                "error: Exception",
                "error: object",
                "such as OrderNotFound error",
            ),
            (
                "py",
                "error: Exception",
                "error: Any",
                "such as OrderNotFound error",
            ),
            (
                "py",
                "error: Exception",
                "error: str",
                "such as OrderNotFound error",
            ),
            (
                "py",
                "error: Exception)",
                "error: Exception, request, extra)",
                "takes one typed error parameter",
            ),
            (
                "py",
                "    def answer(self, error",
                "    @staticmethod\n    def answer(error",
                "decorators",
            ),
            (
                "java",
                "Exception error",
                "Object error",
                "such as OrderNotFound error",
            ),
            (
                "java",
                "Exception error",
                "String error",
                "such as OrderNotFound error",
            ),
            (
                "java",
                "Exception error)",
                "Exception error, Request request, Object extra)",
                "takes one typed error parameter",
            ),
            (
                "java",
                "String answer(",
                "static String answer(",
                "instance method",
            ),
            (
                "kt",
                "error: Exception",
                "error: Any",
                "such as OrderNotFound error",
            ),
            (
                "kt",
                "error: Exception",
                "error: String",
                "such as OrderNotFound error",
            ),
            (
                "kt",
                "answer(error: Exception)",
                "answer()",
                "takes one typed error parameter",
            ),
            (
                "cs",
                "System.Exception error",
                "object error",
                "such as OrderNotFound error",
            ),
            (
                "cs",
                "System.Exception error",
                "string error",
                "such as OrderNotFound error",
            ),
            (
                "cs",
                "public string Answer(",
                "public static string Answer(",
                "instance method",
            ),
            (
                "php",
                "Throwable $error",
                "$error",
                "such as OrderNotFound error",
            ),
            (
                "php",
                "Throwable $error",
                "mixed $error",
                "such as OrderNotFound error",
            ),
            (
                "php",
                "Throwable $error",
                "string $error",
                "such as OrderNotFound error",
            ),
            (
                "php",
                "function answer(",
                "static function answer(",
                "instance method",
            ),
            (
                "dart",
                "Exception error",
                "error",
                "such as OrderNotFound error",
            ),
            (
                "dart",
                "Exception error",
                "Object error",
                "such as OrderNotFound error",
            ),
            (
                "dart",
                "Exception error",
                "dynamic error",
                "such as OrderNotFound error",
            ),
            (
                "dart",
                "Exception error",
                "String error",
                "such as OrderNotFound error",
            ),
            (
                "dart",
                "String answer(",
                "static String answer(",
                "instance method",
            ),
            (
                "rs",
                "error: &std::io::Error",
                "error: std::io::Error",
                "borrows its error",
            ),
            ("rs", "&self, error", "error", "instance method"),
            (
                "rs",
                "error: &std::io::Error",
                "error: &String",
                "such as OrderNotFound error",
            ),
            (
                "rs",
                "error: &std::io::Error",
                "error: &dyn std::any::Any",
                "such as OrderNotFound error",
            ),
            (
                "go",
                "error error",
                "error any",
                "such as OrderNotFound error",
            ),
            (
                "go",
                "error error",
                "error string",
                "such as OrderNotFound error",
            ),
            (
                "go",
                "error error",
                "error interface{}",
                "such as OrderNotFound error",
            ),
            (
                "go",
                "func (handler *OrdersErrorHandler) Answer(",
                "func Answer(",
                "Place annotated",
            ),
            (
                "go",
                "error error)",
                "error error, request *http.Request, extra int)",
                "takes one typed error parameter",
            ),
        ];

        fn marker(source: &str, from: &str, to: &str) -> String {
            source
                .replacen(&format!("@{from}\n"), &format!("@{to}\n"), 1)
                .replacen(&format!("[{from}]"), &format!("[{to}]"), 1)
        }

        fn method_marker_line(source: &str) -> &str {
            source
                .lines()
                .find(|line| line.contains("HandlesError"))
                .expect("method marker line")
        }

        fn with_route_marker(source: &str) -> String {
            let line = Self::method_marker_line(source);
            let route = line.replace("HandlesError", "GetRoute");
            source.replacen(line, &format!("{line}\n{route}"), 1)
        }

        fn without_method_markers(source: &str) -> String {
            let mut lines = Vec::new();
            for line in source.lines() {
                if !line.contains("HandlesError") && !line.contains("ResponseStatus") {
                    lines.push(line);
                }
            }
            lines.join("\n")
        }

        fn generic_rows(source: &str) -> Vec<(String, &'static str)> {
            let mut rows = Vec::new();
            for (from, to, fragment) in Self::MARKER_ROWS {
                rows.push((Self::marker(source, from, to), fragment));
            }
            let argument = source.replacen("HandlesError", "HandlesError(\"OrderNotFound\")", 1);
            rows.push((argument, "without quotes"));
            rows.push((Self::with_route_marker(source), "@HandlesError"));
            rows.push((
                Self::without_method_markers(source),
                "at least one @HandlesError",
            ));
            let status = source.replacen("ResponseStatus(404)", "ResponseStatus(200)", 1);
            rows.push((status, "400 to 599"));
            rows
        }

        fn parse_message(extension: &str, source: &str) -> Option<String> {
            let path = format!("server/controllers/OrdersController.{extension}");
            let source = source
                .replace(
                    "impl OrdersController {",
                    "impl OrdersController {\nfn new() -> Self { Self }\n",
                )
                .replace(
                    "impl OrdersErrorHandler {",
                    "impl OrdersErrorHandler {\nfn new() -> Self { Self }\n",
                );
            super::super::parse(Path::new(&path), &source)
                .err()
                .map(|failure| failure.to_string())
        }
    }

    #[test]
    fn every_yon_language_refuses_error_handler_misuse_with_a_plain_hint() {
        let mut problems = Vec::new();
        for (extension, source, _) in Sources::CASES {
            for (changed, fragment) in Refusals::generic_rows(source) {
                match Refusals::parse_message(extension, &changed) {
                    None => problems.push(format!("{extension}: accepted: {changed}")),
                    Some(message) if !message.contains(fragment) => {
                        problems.push(format!(
                            "{extension}: message {message:?} lacks {fragment:?}"
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
        for (extension, from, to, fragment) in Refusals::TYPE_ROWS {
            let source = Sources::CASES
                .iter()
                .find(|case| case.0 == extension)
                .expect("language case")
                .1;
            assert!(source.contains(from), "{extension}: {from}");
            let changed = source.replacen(from, to, 1);
            match Refusals::parse_message(extension, &changed) {
                None => problems.push(format!("{extension}: accepted {to:?}")),
                Some(message) if !message.contains(fragment) => {
                    problems.push(format!(
                        "{extension} {to:?}: {message:?} lacks {fragment:?}"
                    ));
                }
                Some(_) => {}
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn a_built_in_error_method_answers_the_fixed_status_in_every_language() {
        let spellings = [
            ("js", "{Error}", "{NotSignedIn}"),
            ("ts", "error: Error", "error: NotSignedIn"),
            ("py", "error: Exception", "error: NotSignedIn"),
            ("java", "Exception error", "NotSignedIn error"),
            ("cs", "System.Exception error", "NotSignedIn error"),
            ("kt", "error: Exception", "error: NotSignedIn"),
            ("php", "Throwable $error", "NotSignedIn $error"),
            ("dart", "Exception error", "NotSignedIn error"),
            ("rs", "error: &std::io::Error", "error: &NotSignedIn"),
            ("go", "error error", "error *NotSignedIn"),
        ];
        for (extension, from, to) in spellings {
            let case = Sources::CASES
                .iter()
                .find(|case| case.0 == extension)
                .expect("language case");
            let built_in = case.1.replacen(from, to, 1);
            let without_status = without_status(&built_in);
            let path = format!("server/controllers/OrdersController.{extension}");
            let parsed = super::super::parse(Path::new(&path), &with_new(&without_status))
                .unwrap_or_else(|failure| panic!("{extension}: {failure}"))
                .expect("annotated plan");
            assert_eq!(parsed.plan.errors[0].status, 401, "{extension}");
            let refused = Refusals::parse_message(extension, &built_in)
                .unwrap_or_else(|| panic!("{extension}: accepted @ResponseStatus"));
            assert!(
                refused.contains("NotSignedIn is a built-in error and always answers 401"),
                "{extension}: {refused}"
            );
        }
    }

    struct Lists;

    impl Lists {
        const RUBY: &str = "#[RequestRoute]\nclass OrdersController\n  #[GetRoute]\n  def get_order\n  end\nend\n#[ErrorHandler]\nclass OrdersErrorHandler\n  # @param error [StandardError]\n  # @return [String]\n  #[HandlesError]\n  #[ResponseStatus(404)]\n  def answer(error)\n    ''\n  end\nend\n";

        const ROOT_PARAMETERS: [(&str, &str, &str); 2] = [
            (
                "rs",
                "error: &std::io::Error",
                "error: &dyn std::error::Error",
            ),
            (
                "go",
                "@HandlesError\n",
                "@HandlesError(*OrderNotFound, *OrderConflict)\n",
            ),
        ];

        const EXPECTED: [(&str, [&str; 2]); 11] = [
            ("js", ["OrderNotFound", "OrderConflict"]),
            ("ts", ["OrderNotFound", "OrderConflict"]),
            ("py", ["OrderNotFound", "OrderConflict"]),
            ("java", ["OrderNotFound", "OrderConflict"]),
            ("cs", ["OrderNotFound", "OrderConflict"]),
            ("kt", ["OrderNotFound", "OrderConflict"]),
            ("php", ["OrderNotFound", "OrderConflict"]),
            ("dart", ["OrderNotFound", "OrderConflict"]),
            ("rs", ["&OrderNotFound", "&OrderConflict"]),
            ("go", ["*OrderNotFound", "*OrderConflict"]),
            ("rb", ["OrderNotFound", "OrderConflict"]),
        ];

        fn cases() -> Vec<(&'static str, &'static str)> {
            let mut cases: Vec<(&str, &str)> =
                Sources::CASES.iter().map(|case| (case.0, case.1)).collect();
            cases.push(("rb", Self::RUBY));
            cases
        }

        fn listed(extension: &str, source: &str, types: &str) -> String {
            let mut listed = source.to_owned();
            for (language, from, to) in Self::ROOT_PARAMETERS {
                if language == extension {
                    listed = listed.replacen(from, to, 1);
                }
            }
            listed
                .replacen("HandlesError\n", &format!("HandlesError({types})\n"), 1)
                .replacen("HandlesError]", &format!("HandlesError({types})]"), 1)
        }

        fn expected(extension: &str) -> [&'static str; 2] {
            Self::EXPECTED
                .iter()
                .find(|row| row.0 == extension)
                .expect("expected types")
                .1
        }

        fn parse(extension: &str, source: &str) -> super::super::Parsed {
            let path = format!("server/controllers/OrdersController.{extension}");
            super::super::parse(Path::new(&path), &with_new(source))
                .unwrap_or_else(|failure| panic!("{extension}: {failure}\n{source}"))
                .expect("annotated plan")
        }

        fn source(extension: &str) -> String {
            Self::cases()
                .into_iter()
                .find(|case| case.0 == extension)
                .expect("language case")
                .1
                .to_owned()
        }

        fn listed_as_written(source: &str, types: &str) -> String {
            source
                .replacen("HandlesError\n", &format!("HandlesError({types})\n"), 1)
                .replacen("HandlesError]", &format!("HandlesError({types})]"), 1)
        }

        fn refused(extension: &str, types: &str) -> String {
            let source = Self::source(extension);
            let listed = match extension {
                "go" => Self::listed_as_written(&source, types),
                _ => Self::listed(extension, &source, types),
            };
            Refusals::parse_message(extension, &listed)
                .unwrap_or_else(|| panic!("{extension}: accepted {listed}"))
        }

        fn typescript_handler(methods: &str) -> String {
            format!(
                "@RequestRoute\nclass OrdersController {{\n@GetRoute\ngetOrder() {{}}\n}}\n@ErrorHandler\nclass OrdersErrorHandler {{\n{methods}}}\n"
            )
        }
    }

    #[test]
    fn one_error_method_handles_several_listed_types_in_every_yon_language() {
        for (extension, source) in Lists::cases() {
            let listed = Lists::listed(extension, source, "OrderNotFound, OrderConflict");
            let parsed = Lists::parse(extension, &listed);
            let types: Vec<&str> = parsed
                .plan
                .errors
                .iter()
                .map(|method| method.error_type.as_str())
                .collect();
            assert_eq!(types, Lists::expected(extension), "{extension}");
            let methods: Vec<&str> = parsed
                .plan
                .errors
                .iter()
                .map(|method| method.method.as_str())
                .collect();
            assert_eq!(methods[0], methods[1], "{extension}");
            let statuses: Vec<u16> = parsed
                .plan
                .errors
                .iter()
                .map(|method| method.status)
                .collect();
            assert_eq!(statuses, [404, 404], "{extension}");
            assert!(!parsed.source.contains("HandlesError"), "{extension}");
        }
    }

    #[test]
    fn a_go_error_method_lists_several_types_with_the_go_comment_marker() {
        let source = "package main\n// @RequestRoute\ntype OrdersController struct{}\n// @GetRoute\nfunc (controller *OrdersController) GetOrder() any { return nil }\n// @ErrorHandler\ntype OrdersErrorHandler struct{}\n// @HandlesError(*OrderNotFound, *OrderConflict, *OrderLocked)\n// @ResponseStatus(409)\nfunc (handler *OrdersErrorHandler) Answer(failure error) string { return \"\" }\n";
        let parsed = Lists::parse("go", source);
        let rows: Vec<(&str, &str, &str, u16)> = parsed
            .plan
            .errors
            .iter()
            .map(|method| {
                (
                    method.owner.as_str(),
                    method.method.as_str(),
                    method.error_type.as_str(),
                    method.status,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("OrdersErrorHandler", "Answer", "*OrderNotFound", 409),
                ("OrdersErrorHandler", "Answer", "*OrderConflict", 409),
                ("OrdersErrorHandler", "Answer", "*OrderLocked", 409),
            ]
        );
    }

    #[test]
    fn the_single_type_form_still_reads_the_type_of_the_first_parameter() {
        let parsed = Lists::parse("go", Sources::CASES[9].1);
        assert_eq!(parsed.plan.errors.len(), 1);
        assert_eq!(parsed.plan.errors[0].error_type, "error");
    }

    #[test]
    fn listed_built_in_errors_keep_their_fixed_statuses() {
        let source = Lists::typescript_handler(
            "@HandlesError(NotSignedIn, RoleMissing)\nanswer(error: Error): string { return ''; }\n",
        );
        let parsed = Lists::parse("ts", &source);
        let statuses: Vec<u16> = parsed
            .plan
            .errors
            .iter()
            .map(|method| method.status)
            .collect();
        assert_eq!(statuses, [401, 403]);
    }

    #[test]
    fn a_list_needs_the_root_error_type_on_the_first_parameter() {
        let rows = [
            (
                "ts",
                "error: Error",
                "error: OrderNotFound",
                "the root error type",
            ),
            (
                "go",
                "error error",
                "error *OrderNotFound",
                "the root error type",
            ),
            (
                "java",
                "Exception error",
                "OrderNotFound error",
                "the root error type",
            ),
            (
                "rs",
                "error: &std::io::Error",
                "error: &OrderNotFound",
                "the root error type",
            ),
        ];
        for (extension, from, to, fragment) in rows {
            let source = Sources::CASES
                .iter()
                .find(|case| case.0 == extension)
                .expect("language case")
                .1
                .replacen(from, to, 1);
            let listed = Lists::listed(extension, &source, "OrderNotFound, OrderConflict");
            let message = Refusals::parse_message(extension, &listed)
                .unwrap_or_else(|| panic!("{extension}: accepted {listed}"));
            assert!(message.contains(fragment), "{extension}: {message}");
        }
    }

    #[test]
    fn a_list_refuses_names_that_are_not_error_types() {
        for types in [
            "\"OrderNotFound\"",
            "OrderNotFound,",
            "OrderNotFound, any",
            "OrderNotFound | OrderConflict",
        ] {
            let listed = Lists::listed("ts", Sources::CASES[1].1, types);
            let message = Refusals::parse_message("ts", &listed)
                .unwrap_or_else(|| panic!("accepted {types}"));
            assert!(message.contains("without quotes"), "{types}: {message}");
        }
    }

    #[test]
    fn a_list_refuses_pointer_marks_that_the_language_does_not_use() {
        let rows = [
            ("ts", "*OrderNotFound, OrderConflict"),
            ("java", "OrderNotFound, *OrderConflict"),
            ("go", "&OrderNotFound, *OrderConflict"),
            ("go", "**OrderNotFound, *OrderConflict"),
            ("rs", "*OrderNotFound, OrderConflict"),
            ("rs", "&&OrderNotFound, OrderConflict"),
        ];
        for (extension, types) in rows {
            let message = Lists::refused(extension, types);
            assert!(message.contains("mark"), "{extension} {types}: {message}");
        }
    }

    #[test]
    fn a_list_refuses_class_literals() {
        let rows = [
            ("java", "OrderNotFound.class, OrderConflict"),
            ("kt", "OrderNotFound::class, OrderConflict"),
            ("php", "OrderNotFound::class, OrderConflict"),
        ];
        for (extension, types) in rows {
            let message = Lists::refused(extension, types);
            assert!(
                message.contains("::class"),
                "{extension} {types}: {message}"
            );
        }
    }

    #[test]
    fn a_list_accepts_every_root_error_type_that_the_dispatcher_accepts() {
        let rows = [
            ("dart", "Exception error", "Object error"),
            ("py", "error: Exception", "error: BaseException"),
            ("php", "Throwable $error", "throwable $error"),
            ("kt", "error: Exception", "error: java.lang.Exception"),
            (
                "rs",
                "error: &std::io::Error",
                "error: &(dyn std::error::Error + Send + Sync)",
            ),
        ];
        for (extension, from, to) in rows {
            let source = Lists::source(extension).replacen(from, to, 1);
            assert!(source.contains(to), "{extension}: {to}");
            let listed = Lists::listed_as_written(&source, "OrderNotFound, OrderConflict");
            let parsed = Lists::parse(extension, &listed);
            assert_eq!(parsed.plan.errors.len(), 2, "{extension}");
        }
    }

    #[test]
    fn a_list_with_a_specific_parameter_type_names_the_single_form() {
        let source = Lists::source("ts").replacen("error: Error", "error: OrderNotFound", 1);
        let listed = Lists::listed("ts", &source, "OrderNotFound");
        let message = Refusals::parse_message("ts", &listed).expect("refused");
        assert!(message.contains("@HandlesError alone"), "{message}");
    }

    #[test]
    fn a_go_type_listed_twice_stops_the_build_with_yc2016() {
        let source = "package main\n// @RequestRoute\ntype OrdersController struct{}\n// @GetRoute\nfunc (controller *OrdersController) GetOrder() any { return nil }\n// @ErrorHandler\ntype OrdersErrorHandler struct{}\n// @HandlesError(*OrderNotFound, *OrderNotFound)\nfunc (handler *OrdersErrorHandler) Answer(failure error) string { return \"\" }\n";
        let message = Refusals::parse_message("go", source).expect("refused");
        assert!(message.contains("YC2016"), "{message}");
    }

    #[test]
    fn a_php_type_listed_twice_in_another_case_or_with_a_leading_slash_stops_the_build_with_yc2016()
    {
        for types in [
            "OrderNotFound, ordernotfound",
            "OrderNotFound, \\OrderNotFound",
        ] {
            let message = Lists::refused("php", types);
            assert!(message.contains("YC2016"), "{types}: {message}");
        }
    }

    #[test]
    fn a_type_listed_twice_in_one_error_handler_stops_the_build_with_yc2016() {
        let sources = [
            "@HandlesError(OrderNotFound, OrderNotFound)\nanswer(error: Error): string { return ''; }\n",
            "@HandlesError(OrderNotFound, OrderConflict)\nanswer(error: Error): string { return ''; }\n@HandlesError(OrderLocked, OrderNotFound)\nother(error: Error): string { return ''; }\n",
            "@HandlesError(OrderNotFound, OrderConflict)\nanswer(error: Error): string { return ''; }\n@HandlesError\nother(error: OrderConflict): string { return ''; }\n",
        ];
        for methods in sources {
            let source = Lists::typescript_handler(methods);
            let message = Refusals::parse_message("ts", &source)
                .unwrap_or_else(|| panic!("accepted {source}"));
            assert!(message.contains("YC2016"), "{message}");
            assert!(message.contains("OrdersErrorHandler"), "{message}");
            assert!(message.contains("more than once"), "{message}");
        }
    }

    #[test]
    fn a_type_handled_by_two_error_handler_classes_keeps_the_project_rule() {
        let source = format!(
            "{}\n@ErrorHandler\nclass OtherErrorHandler {{\n@HandlesError(OrderNotFound, Error)\nanswer(error: Error) {{}}\n}}",
            Sources::CASES[1].1
        );
        let message = Refusals::parse_message("ts", &source).expect("duplicate type");
        assert!(
            message.contains("Each error type needs one handler"),
            "{message}"
        );
        assert!(!message.contains("YC2016"), "{message}");
    }

    fn without_status(source: &str) -> String {
        let kept: Vec<&str> = source
            .split('\n')
            .filter(|line| !line.contains("ResponseStatus(404)"))
            .collect();
        kept.join("\n")
    }

    fn with_new(source: &str) -> String {
        source
            .replace(
                "impl OrdersController {",
                "impl OrdersController {\nfn new() -> Self { Self }\n",
            )
            .replace(
                "impl OrdersErrorHandler {",
                "impl OrdersErrorHandler {\nfn new() -> Self { Self }\n",
            )
    }
}
