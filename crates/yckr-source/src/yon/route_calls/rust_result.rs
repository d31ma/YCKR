use super::RouteCalls;
use crate::yon::error_calls::{ErrorCalls, rust::RustErrors};
use std::fmt::Write as _;
use yckr_core::plan::{Plan, Route};

pub(super) struct RustResult;

impl RustResult {
    const OWN_ANSWER: &'static str = "(&__YonRouteError(&error)).__yon_answer__()";
    const ANSWERS: &'static str = r"
#[allow(dead_code)]
struct __YonRouteError<'error, E>(&'error E);
#[allow(dead_code)]
trait __YonKnownError {
    fn __yon_answer__(&self) -> __YonAnswer;
}
impl<E: YonFailure> __YonKnownError for __YonRouteError<'_, E> {
    fn __yon_answer__(&self) -> __YonAnswer {
        __YonAnswer::failed(self.0)
    }
}
#[allow(dead_code)]
trait __YonOtherError {
    fn __yon_answer__(&self) -> __YonAnswer;
}
impl<E> __YonOtherError for &__YonRouteError<'_, E> {
    fn __yon_answer__(&self) -> __YonAnswer {
        __yon_error_failure__()
    }
}
";
    const CAUSES: &'static str = r"#[allow(dead_code)]
trait __YonStandardCause {
    fn __yon_cause__(&self) -> Option<&(dyn std::error::Error + 'static)>;
}
impl<E: std::error::Error + 'static> __YonStandardCause for __YonRouteError<'_, E> {
    fn __yon_cause__(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.0)
    }
}
#[allow(dead_code)]
trait __YonBoxedCause {
    fn __yon_cause__(&self) -> Option<&(dyn std::error::Error + 'static)>;
}
#[allow(dead_code)]
trait __YonNoCause {
    fn __yon_cause__(&self) -> Option<&(dyn std::error::Error + 'static)>;
}
impl<E> __YonNoCause for &__YonRouteError<'_, E> {
    fn __yon_cause__(&self) -> Option<&(dyn std::error::Error + 'static)> {
        None
    }
}
";
    const BOXED_CAUSE: &'static str = r"impl __YonBoxedCause for __YonRouteError<'_, Box<{boxed}>> {
    fn __yon_cause__(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&**self.0)
    }
}
";
    const BOXED_ERRORS: [&'static str; 4] = [
        "dyn std::error::Error",
        "dyn std::error::Error + Send",
        "dyn std::error::Error + Sync",
        "dyn std::error::Error + Send + Sync",
    ];

    pub(super) fn returned_by(route: &Route) -> bool {
        !route.streaming && RustErrors::result_error(&route.returns).is_some()
    }

    pub(super) fn arm(plan: &Plan, route: &Route, call: &str) -> String {
        format!(
            "        {} => match {call} {{ Ok(value) => yon_response(value), Err(error) => {} }},\n",
            RouteCalls::pattern(route),
            Self::failure(plan)
        )
    }

    fn failure(plan: &Plan) -> String {
        if plan.errors.is_empty() {
            return Self::OWN_ANSWER.to_owned();
        }
        format!(
            "match (&__YonRouteError(&error)).__yon_cause__() {{ Some(cause) => __yon_handle_error__(cause, request{}), None => {} }}",
            ErrorCalls::arguments(plan, "rs"),
            Self::OWN_ANSWER
        )
    }

    pub(super) fn support(plan: &Plan) -> String {
        if !plan.routes.iter().any(Self::returned_by) {
            return String::new();
        }
        let failure = if plan.errors.is_empty() {
            RustErrors::UNHANDLED_FAILURE.to_owned()
        } else {
            Self::causes()
        };
        format!("{}{failure}", Self::ANSWERS)
    }

    fn causes() -> String {
        let mut source = Self::CAUSES.to_owned();
        for boxed in Self::BOXED_ERRORS {
            let _ = write!(source, "{}", Self::BOXED_CAUSE.replace("{boxed}", boxed));
        }
        source
    }
}
