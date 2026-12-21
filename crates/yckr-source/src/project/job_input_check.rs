use super::DeclaredJob;
use yckr_core::failure::{Failure, diagnostic};
use yckr_core::plan::Route;
use yckr_diagnostics::Diagnostic;

pub(super) struct JobInputCheck;

impl JobInputCheck {
    const CODE: u16 = 1504;
    const HELP: &'static str = "A route with @StartsJob returns the input of the job: the one model the job worker's POST takes. Make the two types the same.";

    pub(super) fn refusals(routes: &[(&str, &Route)], jobs: &[DeclaredJob]) -> Vec<Diagnostic> {
        routes
            .iter()
            .filter_map(|(path, route)| Self::refusal(path, route, jobs))
            .collect()
    }

    fn refusal(path: &str, route: &Route, jobs: &[DeclaredJob]) -> Option<Diagnostic> {
        let name = route.starts_job.as_deref()?;
        let job = jobs.iter().find(|job| job.name() == name)?;
        let matches = job.input() == Some(route.returns.as_str());
        (!matches).then(|| Self::mismatch(path, route, job))
    }

    fn mismatch(path: &str, route: &Route, job: &DeclaredJob) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(Self::CODE),
            Self::message(path, route, job),
            Some(String::from(Self::HELP)),
            None,
        )
    }

    fn message(path: &str, route: &Route, job: &DeclaredJob) -> String {
        let returns = &route.returns;
        let name = job.name();
        let worker = job.relative();
        job.input().map_or_else(
            || format!("'{path}' starts the job '{name}' with a {returns}, but the job worker '{worker}' takes no input"),
            |input| format!("'{path}' starts the job '{name}' with a {returns}, but the job worker '{worker}' takes a {input}"),
        )
    }
}
