use super::DeclaredJob;
use yckr_core::failure::{Failure, diagnostic};
use yckr_core::plan::Route;
use yckr_core::route_types::RouteTypes;
use yckr_diagnostics::Diagnostic;

pub(super) struct JobInputCheck;

impl JobInputCheck {
    const CODE: u16 = 1504;
    const HELP: &'static str = "A route with @StartsJob returns the input of the job: the one model the job worker's POST takes. Make the two types the same.";
    const RETURNS_TAG: &'static str = "@returns";

    pub(super) fn refusals(routes: &[(&str, &Route)], jobs: &[DeclaredJob]) -> Vec<Diagnostic> {
        routes
            .iter()
            .filter_map(|(path, route)| Self::refusal(path, route, jobs))
            .collect()
    }

    fn refusal(path: &str, route: &Route, jobs: &[DeclaredJob]) -> Option<Diagnostic> {
        let name = route.starts_job.as_deref()?;
        let job = jobs.iter().find(|job| job.name() == name)?;
        let returns = Self::returns(route);
        let matches = job.input() == Some(returns.as_str());
        (!matches).then(|| Self::mismatch(path, &returns, job))
    }

    fn returns(route: &Route) -> String {
        if !route.returns.is_empty() {
            return route.returns.clone();
        }
        RouteTypes::documented_type(&route.documentation, Self::RETURNS_TAG, "")
    }

    fn mismatch(path: &str, returns: &str, job: &DeclaredJob) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(Self::CODE),
            Self::message(path, returns, job),
            Some(String::from(Self::HELP)),
            None,
        )
    }

    fn message(path: &str, returns: &str, job: &DeclaredJob) -> String {
        if returns.is_empty() {
            return Self::untyped_message(path, job);
        }
        Self::typed_message(path, returns, job)
    }

    fn untyped_message(path: &str, job: &DeclaredJob) -> String {
        let name = job.name();
        let input = job.input().unwrap_or("Model");
        format!(
            "'{path}' starts the job '{name}', but its route has no return type. Write the job input as its return type: '-> {input}' in Python, ': {input}' where the language types returns, or a doc comment line '@returns {{{input}}}' (JavaScript) or '@return {input}' (Ruby, PHP, Lua)"
        )
    }

    fn typed_message(path: &str, returns: &str, job: &DeclaredJob) -> String {
        let name = job.name();
        let worker = job.relative();
        job.input().map_or_else(
            || format!("'{path}' starts the job '{name}' with a {returns}, but the job worker '{worker}' takes no input"),
            |input| format!("'{path}' starts the job '{name}' with a {returns}, but the job worker '{worker}' takes a {input}"),
        )
    }
}
