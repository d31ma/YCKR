use super::RouteCalls;
use super::javascript_value::JavaScriptValue;
use crate::yon::built_in_errors::BuiltInErrors;
use std::fmt::Write as _;
use yckr_core::plan::{ParameterSource, Plan, Route, RouteParameter};

pub(super) struct JavaScriptRoutes;

impl JavaScriptRoutes {
    const BUILT_IN_CASE: &'static str = "  if (request.route === '{route}') return __yon_handle_error__(__yon_built_in_error__(values[0]), request{arguments});\n";

    pub(super) fn functions(plan: &Plan, typed: bool) -> String {
        let mut output = String::new();
        let errors = !plan.errors.is_empty();
        let error_arguments = super::super::error_calls::ErrorCalls::parameters(
            plan,
            if typed { "ts" } else { "js" },
        );
        for verb in RouteCalls::verbs(plan) {
            let signature = if typed {
                let returns = if errors { "Promise<any>" } else { "any" };
                format!(
                    "controller: {}, request: any{error_arguments}): {returns}",
                    plan.controller
                )
            } else {
                format!("controller, request{error_arguments})")
            };
            let asynchronous = if errors { "async " } else { "" };
            let guarded = if errors { "  try {\n" } else { "" };
            let list_type = if typed { ": any[]" } else { "" };
            let _ = write!(
                output,
                "{asynchronous}function __yon_route_{verb}__({signature} {{\n  const values{list_type} = request.arguments ?? [];\n{}{guarded}  switch (request.route) {{\n",
                BuiltInErrors::route_case(plan, "js", Self::BUILT_IN_CASE)
            );
            for route in RouteCalls::routes_for(plan, verb) {
                let _ = writeln!(
                    output,
                    "    case {}: return {}controller.{}({});",
                    RouteCalls::pattern(route),
                    if errors { "await " } else { "" },
                    route.method,
                    Self::route_arguments(route, typed)
                );
            }
            output
                .push_str("  }\n  throw new Error('No controller method answers this route.');\n");
            if errors {
                let arguments = super::super::error_calls::ErrorCalls::arguments(plan, "js");
                let _ = writeln!(
                    output,
                    "  }} catch (error) {{ return __yon_handle_error__(error, request{arguments}); }}"
                );
            }
            output.push_str("}\n");
        }
        output
    }

    pub(super) fn job_arguments(route: &Route, typed: bool, frame: &str) -> String {
        Self::arguments(route, &Self::request(typed, frame), |_, _| {
            format!("{frame}.arguments?.[0]")
        })
    }

    fn route_arguments(route: &Route, typed: bool) -> String {
        Self::arguments(
            route,
            &Self::request(typed, "request"),
            |parameter, index| JavaScriptValue::argument(route, parameter, index),
        )
    }

    fn request(typed: bool, frame: &str) -> String {
        if typed {
            return format!("(globalThis as any).YonHttp.request({frame})");
        }
        format!("YonHttp.request({frame})")
    }

    fn arguments(
        route: &Route,
        request: &str,
        value: impl Fn(&RouteParameter, usize) -> String,
    ) -> String {
        let mut arguments = Vec::new();
        for (index, parameter) in route.parameters.iter().enumerate() {
            if parameter.source == ParameterSource::Request {
                arguments.push(request.to_owned());
            } else {
                arguments.push(value(parameter, index));
            }
        }
        arguments.join(", ")
    }
}
