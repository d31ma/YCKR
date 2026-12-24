use std::path::Path;
use std::process::Command;

struct ResultRoutes;

impl ResultRoutes {
    const RUNTIME: &'static str = include_str!("../../../tests/fixtures/rust_route_errors.rs");
    const HANDLER: &'static str = "#[ErrorHandler]\nstruct DiskErrorHandler {}\nimpl DiskErrorHandler {\n    fn new() -> Self { Self {} }\n    #[HandlesError]\n    #[ResponseStatus(409)]\n    fn full(&self, failure: &DiskFull) -> String { String::from(\"handled\") }\n}\n";
    const UNHANDLED: &'static str = "500 true {\"error\":\"Yon controller execution failed.\"}";
    const ROUTES: [(&'static str, &'static str, &'static str); 10] = [
        ("fine", "std::io::Error", "Ok(String::from(\"fine\"))"),
        ("full", "DiskFull", "Err(DiskFull)"),
        (
            "io",
            "std::io::Error",
            "Err(std::io::Error::other(DiskFull))",
        ),
        (
            "text",
            "String",
            "Err(String::from(\"PRIVATE_ERROR_SENTINEL\"))",
        ),
        ("owned", "Owned", "Err(Owned)"),
        (
            "boxed",
            "Box<dyn std::error::Error>",
            "Err(Box::new(DiskFull))",
        ),
        (
            "sent",
            "Box<dyn std::error::Error + Send>",
            "Err(Box::new(DiskFull))",
        ),
        (
            "shared",
            "Box<dyn std::error::Error + Send + Sync>",
            "Err(Box::new(DiskFull))",
        ),
        ("named", "AnyFailure", "Err(Box::new(DiskFull))"),
        (
            "other",
            "Box<dyn std::error::Error>",
            "Err(Box::new(std::io::Error::other(\"PRIVATE_ERROR_SENTINEL\")))",
        ),
    ];

    fn method((name, error, body): &(&str, &str, &str)) -> String {
        format!(
            "    #[GetRoute(\"/{name}\")]\n    fn get_{name}(&self) -> Result<String, {error}> {{ {body} }}\n"
        )
    }

    fn controller(methods: &str) -> String {
        format!(
            "#[RequestRoute(\"/files\")]\n#[Public]\nstruct FilesController {{}}\nimpl FilesController {{\n    fn new() -> Self {{ Self {{}} }}\n{methods}}}\n"
        )
    }

    fn lowered(handler: &str, methods: &str) -> String {
        let source = format!("{handler}{}", Self::controller(methods));
        crate::yon::lower_with_routes(
            Path::new("server/controllers/FilesController.rs"),
            &source,
            None,
        )
        .expect("Rust routes")
        .expect("lowered")
        .source
    }

    fn one(handler: &str, error: &str, body: &str) -> String {
        Self::lowered(handler, &Self::method(&("one", error, body)))
    }

    fn answers(handler: &str) -> String {
        let methods: String = Self::ROUTES.iter().map(Self::method).collect();
        let folder = tempfile::tempdir().expect("folder");
        let source = folder.path().join("routes.rs");
        let program = folder
            .path()
            .join(format!("routes{}", std::env::consts::EXE_SUFFIX));
        let lowered = Self::lowered(handler, &methods);
        std::fs::write(&source, format!("{}{lowered}", Self::RUNTIME)).expect("source");
        let mut compiler = Command::new("rustc");
        compiler
            .args(["--edition", "2024", "-A", "warnings"])
            .arg(&source)
            .arg("-o")
            .arg(&program);
        Self::output(&mut compiler);
        let routes = Self::ROUTES.map(|(name, _, _)| format!("/files/{name}"));
        Self::output(Command::new(&program).args(routes))
    }

    fn output(command: &mut Command) -> String {
        let output = command.output().expect("command");
        let problems = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{problems}");
        String::from_utf8(output.stdout).expect("text")
    }

    fn expected(answers: [&str; 10]) -> String {
        let lines: Vec<String> = Self::ROUTES
            .iter()
            .zip(answers)
            .map(|((name, _, _), answer)| format!("/files/{name} {answer}\n"))
            .collect();
        lines.concat()
    }
}

#[test]
fn a_result_route_without_error_methods_answers_its_error_itself() {
    let lowered = ResultRoutes::one("", "std::io::Error", "Ok(String::new())");
    assert!(
        lowered.contains(
            "=> match controller.get_one() { Ok(value) => yon_response(value), Err(error) => (&__YonRouteError(&error)).__yon_answer__() },"
        ),
        "{lowered}"
    );
    assert!(!lowered.contains("__yon_handle_error__"), "{lowered}");
}

#[test]
fn a_result_route_with_a_matching_error_method_asks_it() {
    let lowered = ResultRoutes::one(ResultRoutes::HANDLER, "DiskFull", "Err(DiskFull)");
    assert!(
        lowered.contains(
            "Some(cause) => __yon_handle_error__(cause, request, handler0), None => (&__YonRouteError(&error)).__yon_answer__()"
        ),
        "{lowered}"
    );
    assert!(
        lowered.contains("error.downcast_ref::<DiskFull>()"),
        "{lowered}"
    );
}

#[test]
fn a_result_route_without_a_matching_error_method_ends_in_the_same_failure() {
    let lowered = ResultRoutes::one(ResultRoutes::HANDLER, "std::io::Error", "Ok(String::new())");
    assert!(
        lowered.contains("Some(cause) => __yon_handle_error__(cause, request, handler0)"),
        "{lowered}"
    );
    let failures = lowered.matches("fn __yon_error_failure__()").count();
    assert_eq!(failures, 1, "{lowered}");
}

#[test]
fn a_route_without_a_result_holds_no_error_code() {
    let lowered = ResultRoutes::lowered(
        "",
        "    #[GetRoute]\n    fn get_all(&self) -> String { String::new() }\n",
    );
    assert!(
        lowered.contains("=> yon_response(controller.get_all()),"),
        "{lowered}"
    );
    assert!(!lowered.contains("__YonRouteError"), "{lowered}");
}

#[test]
fn every_error_type_compiles_and_answers_without_error_methods() {
    let unhandled = ResultRoutes::UNHANDLED;
    let expected = ResultRoutes::expected([
        "200 false fine",
        unhandled,
        unhandled,
        unhandled,
        "500 true owned",
        unhandled,
        unhandled,
        unhandled,
        unhandled,
        unhandled,
    ]);
    assert_eq!(ResultRoutes::answers(""), expected);
}

#[test]
fn every_error_type_compiles_and_answers_with_an_error_method() {
    let unhandled = ResultRoutes::UNHANDLED;
    let handled = "409 false handled";
    let expected = ResultRoutes::expected([
        "200 false fine",
        handled,
        unhandled,
        unhandled,
        "500 true owned",
        handled,
        handled,
        handled,
        handled,
        unhandled,
    ]);
    assert_eq!(ResultRoutes::answers(ResultRoutes::HANDLER), expected);
}
