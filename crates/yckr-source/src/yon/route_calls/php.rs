use super::RouteCalls;
use crate::yon::built_in_errors::BuiltInErrors;
use std::fmt::Write as _;
use yckr_core::php_doc::PhpDoc;
use yckr_core::plan::{ParameterSource, Plan, Route};

pub(super) struct PhpRoutes;

impl PhpRoutes {
    const BUILT_IN_CASE: &'static str = "    if ($request->route() === '{route}') return __yon_handle_error__(__yon_built_in_error__($values[0] ?? null), $request{arguments});\n";

    pub(super) fn functions(plan: &Plan) -> String {
        let mut output = String::new();
        let errors = !plan.errors.is_empty();
        let parameters = super::super::error_calls::ErrorCalls::parameters(plan, "php");
        for verb in RouteCalls::verbs(plan) {
            let guard = if errors { "    try {\n" } else { "" };
            let _ = write!(
                output,
                "function __yon_route_{verb}__($controller, $request{parameters}) {{\n    $values = $request->arguments();\n{}{guard}    switch ($request->route()) {{\n",
                BuiltInErrors::route_case(plan, "php", Self::BUILT_IN_CASE)
            );
            for route in RouteCalls::routes_for(plan, verb) {
                let _ = writeln!(
                    output,
                    "        case {}: return $controller->{}({});",
                    RouteCalls::pattern(route),
                    route.method,
                    Self::route_arguments(route)
                );
            }
            output.push_str("    }\n    throw new \\RuntimeException('No controller method answers this route.');\n");
            if errors {
                let arguments = super::super::error_calls::ErrorCalls::arguments(plan, "php");
                let _ = writeln!(
                    output,
                    "    }} catch (\\Throwable $error) {{ return __yon_handle_error__($error, $request{arguments}); }}"
                );
            }
            output.push_str("}\n");
        }
        output
    }

    pub(super) fn job_arguments(route: &Route, frame: &str) -> String {
        Self::arguments(route, frame, |_| format!("{frame}->arguments()[0] ?? null"))
    }

    fn route_arguments(route: &Route) -> String {
        Self::arguments(route, "$request", |index| format!("$values[{index}]"))
    }

    fn arguments(route: &Route, frame: &str, value: impl Fn(usize) -> String) -> String {
        let mut arguments = Vec::new();
        for (index, parameter) in route.parameters.iter().enumerate() {
            if parameter.source == ParameterSource::Request {
                arguments.push(frame.to_owned());
                continue;
            }
            arguments.push(Self::read(&parameter.type_text, value(index)));
        }
        arguments.join(", ")
    }

    fn read(type_text: &str, value: String) -> String {
        let converts = RouteCalls::needs_conversion("php", type_text);
        let class = type_text.trim_start_matches('?');
        let single = !class.contains(['<', '[']) && class != "array";
        match PhpDoc::list_item(type_text) {
            Some(item) if converts => format!("YonModels::readList({item}::class, {value})"),
            _ if converts && single => format!("YonModels::read({class}::class, {value})"),
            _ => value,
        }
    }
}
