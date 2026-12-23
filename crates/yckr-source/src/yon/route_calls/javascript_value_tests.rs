use super::RouteCalls;
use yckr_core::plan::{ParameterSource, Plan, Route, RouteParameter};

fn generated(extension: &str, type_text: &str, documentation: &str) -> String {
    let parameter = RouteParameter {
        source: ParameterSource::Query,
        name: String::from("hours"),
        code_name: String::from("hours"),
        type_text: String::from(type_text),
        shape: yckr_core::shape::Shape::Any,
    };
    let route = Route {
        verb: String::from("GET"),
        method: String::from("list"),
        pattern: Some(String::from("/")),
        documentation: String::from(documentation),
        parameters: vec![parameter],
        ..Route::default()
    };
    let plan = Plan {
        providers: Vec::new(),
        controller: String::from("HoursController"),
        routes: vec![route],
        errors: Vec::new(),
    };
    RouteCalls::functions(extension, &plan, "").expect("route functions")
}

#[test]
fn a_missing_optional_value_arrives_as_undefined() {
    for (extension, type_text, documentation) in [
        ("ts", "number | undefined", ""),
        ("ts", "number | null | undefined", ""),
        ("js", "", "/**\n * @param {number} [hours]\n */"),
        ("js", "", "/**\n * @param {number} [hours=8]\n */"),
    ] {
        let output = generated(extension, type_text, documentation);
        assert!(
            output.contains("controller.list(values[0] ?? undefined)"),
            "{output}"
        );
    }
}

#[test]
fn a_value_that_may_be_null_stays_null() {
    for (extension, type_text, documentation) in [
        ("ts", "number", ""),
        ("ts", "number | null", ""),
        ("js", "", "/**\n * @param {?number} hours\n */"),
    ] {
        let output = generated(extension, type_text, documentation);
        assert!(output.contains("controller.list(values[0])"), "{output}");
    }
}
