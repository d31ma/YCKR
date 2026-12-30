use super::RouteCalls;
use crate::yon::built_in_errors::BuiltInErrors;
use std::fmt::Write as _;
use yckr_core::plan::{ParameterSource, Plan, Route};

pub(super) struct JavaRoutes;

impl JavaRoutes {
    const BUILT_IN_CASE: &'static str = "        if (route.equals(\"{route}\")) return __YonErrors.handle(__YonBuiltInErrors.create(values.isEmpty() ? null : values.get(0)), request{arguments});\n";

    const JOB_INPUT: &'static str =
        "request.arguments().isEmpty() ? null : request.arguments().get(0)";

    pub(super) fn functions(plan: &Plan) -> String {
        let mut output = String::from("\nfinal class __YonRoutes {\n");
        let errors = !plan.errors.is_empty();
        let parameters = super::super::error_calls::ErrorCalls::parameters(plan, "java");
        for verb in RouteCalls::verbs(plan) {
            let guard = if errors { "        try {\n" } else { "" };
            let _ = write!(
                output,
                "    static Object __yon_route_{verb}__({} controller, __YonFrame request{parameters}) throws Exception {{\n        java.util.List<Object> values = request.arguments();\n        String route = request.route();\n{}{guard}",
                plan.controller,
                BuiltInErrors::route_case(plan, "java", Self::BUILT_IN_CASE)
            );
            for route in RouteCalls::routes_for(plan, verb) {
                let call = format!(
                    "controller.{}({})",
                    route.method,
                    Self::route_arguments(&plan.controller, route)
                );
                let body = if route.returns == "void" {
                    format!("{{ {call}; return null; }}")
                } else {
                    format!("return {call};")
                };
                let _ = writeln!(
                    output,
                    "        if (route.equals({})) {body}",
                    RouteCalls::pattern(route)
                );
            }
            output.push_str("        throw new IllegalStateException(\"No controller method answers this route.\");\n");
            if errors {
                let arguments = super::super::error_calls::ErrorCalls::arguments(plan, "java");
                let _ = writeln!(
                    output,
                    "        }} catch (Exception error) {{ return __YonErrors.handle(error, request{arguments}); }}"
                );
            }
            output.push_str("    }\n");
        }
        output.push_str("}\n");
        output
    }

    pub(super) fn job_arguments(controller: &str, route: &Route) -> String {
        Self::arguments(controller, route, |_| Self::JOB_INPUT.to_owned())
    }

    fn route_arguments(controller: &str, route: &Route) -> String {
        Self::arguments(controller, route, |index| format!("values.get({index})"))
    }

    fn argument(controller: &str, route: &Route, index: usize, value: &str) -> String {
        format!(
            "({}) YonModels.argument({controller}.class, \"{}\", {}, {index}, {value})",
            route.parameters[index].type_text,
            route.method,
            route.parameters.len()
        )
    }

    fn arguments(controller: &str, route: &Route, value: impl Fn(usize) -> String) -> String {
        let mut arguments = Vec::new();
        for (index, parameter) in route.parameters.iter().enumerate() {
            if parameter.source == ParameterSource::Request {
                arguments.push(String::from("Yon.exchange(request)"));
                continue;
            }
            arguments.push(Self::argument(controller, route, index, &value(index)));
        }
        arguments.join(", ")
    }
}
