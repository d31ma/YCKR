use crate::route_types::TypeText;
use yckr_core::plan::{ParameterSource, Plan, Route};
use yckr_core::shape::Shape;

mod csharp;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod csharp_task_tests;
mod dart;
mod go;
mod java;
mod javascript;
mod javascript_value;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod javascript_value_tests;
mod kotlin;
mod php;
mod python;
mod ruby;
mod rust;
mod rust_result;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod rust_result_tests;

pub struct RouteCalls;

impl RouteCalls {
    const NOTHING: [&'static str; 2] = ["void", "unit"];
    const KOTLIN_RESULT: &'static str = "result";
    const KOTLIN_RESULT_OR_NULL: &'static str = "if (result === kotlin.Unit) null else result";

    pub fn error_owners(plan: &Plan) -> Vec<(usize, &str)> {
        let mut owners = Vec::new();
        for (index, provider) in plan.providers.iter().enumerate() {
            if plan
                .errors
                .iter()
                .any(|method| method.owner == provider.name)
            {
                owners.push((index, provider.name.as_str()));
            }
        }
        owners
    }

    pub fn invocation_errors(
        route: &Route,
        controller: &str,
        separator: &str,
        request: &str,
        errors: &[String],
    ) -> String {
        if !route.dispatcher || errors.is_empty() {
            return Self::invocation_with(route, controller, separator, request);
        }
        format!(
            "{}({controller}, {request}, {})",
            route.method,
            errors.join(", ")
        )
    }

    pub fn present(plan: &Plan) -> bool {
        plan.routes.iter().any(|route| route.pattern.is_some())
    }

    pub fn answers_nothing(route: &Route) -> bool {
        Self::NOTHING.contains(&route.returns.as_str())
    }

    pub fn kotlin_answer(route: &Route) -> &'static str {
        if route.dispatcher {
            return Self::KOTLIN_RESULT;
        }
        Self::KOTLIN_RESULT_OR_NULL
    }

    pub fn takes_job_input(route: &Route) -> bool {
        let read = route
            .parameters
            .iter()
            .any(|parameter| parameter.source == ParameterSource::Body);
        [route.pattern.is_none(), read] == [true, true]
    }

    pub fn request_argument(extension: &str, route: &Route, frame: &str) -> String {
        match (route.takes_request, route.dispatcher) {
            (false, _) => String::new(),
            (true, true) => frame.to_owned(),
            (true, false) => Self::native_request(extension, frame),
        }
    }

    fn native_request(extension: &str, frame: &str) -> String {
        match extension {
            "java" | "kt" => format!("Yon.exchange({frame})"),
            "cs" => format!("YonHttp.Request({frame})"),
            "js" | "ts" | "py" | "rb" => format!("YonHttp.request({frame})"),
            "dart" => format!("_yonShelfRequest({frame})"),
            "rs" => format!("&yon_native_request({frame})"),
            "go" => format!("yonNativeRequest({frame})"),
            _ => frame.to_owned(),
        }
    }

    pub fn worker_arguments(
        extension: &str,
        controller: &str,
        route: &Route,
        request: &str,
    ) -> String {
        Self::takes_job_input(route)
            .then(|| Self::job_arguments(extension, controller, route))
            .flatten()
            .unwrap_or_else(|| request.to_owned())
    }

    fn job_arguments(extension: &str, controller: &str, route: &Route) -> Option<String> {
        match extension {
            "java" => Some(java::JavaRoutes::job_arguments(controller, route)),
            "kt" => Some(kotlin::KotlinRoutes::job_arguments(controller, route)),
            "cs" => Some(csharp::CSharpRoutes::job_arguments(route)),
            _ => None,
        }
    }

    pub fn frame_arguments(extension: &str, route: &Route, frame: &str, request: &str) -> String {
        Self::takes_job_input(route)
            .then(|| Self::frame_job_arguments(extension, route, frame))
            .flatten()
            .unwrap_or_else(|| request.to_owned())
    }

    fn frame_job_arguments(extension: &str, route: &Route, frame: &str) -> Option<String> {
        match extension {
            "js" => Some(javascript::JavaScriptRoutes::job_arguments(
                route, false, frame,
            )),
            "ts" => Some(javascript::JavaScriptRoutes::job_arguments(
                route, true, frame,
            )),
            "py" => Some(python::PythonRoutes::job_arguments(route, frame)),
            "php" => Some(php::PhpRoutes::job_arguments(route, frame)),
            "dart" => Some(dart::DartRoutes::job_arguments(route)),
            "rs" => Some(rust::RustRoutes::job_arguments(route)),
            "go" => Some(go::GoRoutes::arguments(route)),
            _ => None,
        }
    }

    pub fn verb_plan(plan: &Plan, extension: &str) -> Result<Plan, String> {
        let mut routes: Vec<Route> = Vec::new();
        for route in &plan.routes {
            if routes.iter().any(|added| added.verb == route.verb) {
                continue;
            }
            let streaming = Self::streaming(plan, &route.verb)?;
            routes.push(Route {
                verb: route.verb.clone(),
                method: Self::function_name(extension, &route.verb),
                streaming,
                takes_request: true,
                dispatcher: true,
                ..Route::default()
            });
        }
        Ok(Plan {
            providers: plan.providers.clone(),
            controller: plan.controller.clone(),
            routes,
            errors: plan.errors.clone(),
        })
    }

    pub fn borrowed(route: &Route, controller: &str) -> String {
        if route.dispatcher {
            return format!("&{controller}");
        }
        controller.to_owned()
    }

    pub fn invocation(route: &Route, controller: &str, request: &str) -> String {
        Self::invocation_with(route, controller, ".", request)
    }

    pub fn invocation_with(
        route: &Route,
        controller: &str,
        separator: &str,
        request: &str,
    ) -> String {
        if route.dispatcher {
            return format!("{}({controller}, {request})", route.method);
        }
        format!("{controller}{separator}{}({request})", route.method)
    }

    pub fn functions(extension: &str, plan: &Plan, stripped: &str) -> Result<String, String> {
        match extension {
            "js" => Ok(javascript::JavaScriptRoutes::functions(plan, false)),
            "ts" => Ok(javascript::JavaScriptRoutes::functions(plan, true)),
            "py" => Ok(python::PythonRoutes::functions(plan)),
            "rb" => Ok(ruby::RubyRoutes::functions(plan)),
            "php" => Ok(php::PhpRoutes::functions(plan)),
            "java" => Ok(java::JavaRoutes::functions(plan)),
            "kt" => Ok(kotlin::KotlinRoutes::functions(plan)),
            "cs" => Ok(csharp::CSharpRoutes::functions(plan)),
            "rs" => rust::RustRoutes::functions(plan),
            "dart" => Ok(dart::DartRoutes::functions(plan)),
            "go" => go::GoRoutes::functions(plan, stripped),
            _ => Err(format!(
                "@RequestRoute controllers are not available in .{extension} files yet"
            )),
        }
    }

    fn streaming(plan: &Plan, verb: &str) -> Result<bool, String> {
        let mut streaming = 0;
        let mut total = 0;
        for route in &plan.routes {
            if route.verb != verb {
                continue;
            }
            total += 1;
            if route.streaming {
                streaming += 1;
            }
        }
        if streaming != 0 && streaming != total {
            return Err(format!(
                "In one controller, either every {verb} route is a @StreamRoute or none is. Move the @StreamRoute methods to their own controller"
            ));
        }
        Ok(streaming != 0)
    }

    fn function_name(extension: &str, verb: &str) -> String {
        if extension == "rb" {
            return format!("YonGenerated.route_{verb}");
        }
        if matches!(extension, "java" | "cs") {
            return format!("__YonRoutes.__yon_route_{verb}__");
        }
        format!("__yon_route_{verb}__")
    }

    pub fn verbs(plan: &Plan) -> Vec<&str> {
        let mut verbs: Vec<&str> = Vec::new();
        for route in &plan.routes {
            if !verbs.contains(&route.verb.as_str()) {
                verbs.push(&route.verb);
            }
        }
        verbs
    }

    pub fn routes_for<'a>(plan: &'a Plan, verb: &str) -> Vec<&'a Route> {
        plan.routes
            .iter()
            .filter(|route| route.verb == verb)
            .collect()
    }

    pub fn pattern(route: &Route) -> String {
        serde_json::Value::String(route.pattern.clone().unwrap_or_default()).to_string()
    }

    pub(super) fn needs_conversion(extension: &str, type_text: &str) -> bool {
        let Ok(shape) = TypeText::shape(extension, type_text) else {
            return false;
        };
        Self::holds_model(&shape)
    }

    pub fn ruby_descriptor(shape: &Shape) -> Option<String> {
        ruby::RubyRoutes::descriptor(shape)
    }

    fn holds_model(shape: &Shape) -> bool {
        match shape {
            Shape::Model(_) => true,
            Shape::List(inner) | Shape::Optional(inner) => Self::holds_model(inner),
            _ => false,
        }
    }
}
