use super::{DeclaredJob, JobInputCheck};
use std::collections::BTreeSet;
use yckr_core::failure::{Failure, diagnostic};
use yckr_core::plan::{ParameterSource, Route};
use yckr_diagnostics::Diagnostic;

pub(super) struct JobCheck;

impl JobCheck {
    const CODE: u16 = 1504;
    const HELP: &'static str = "A job name is the file name of a worker in server/workers that has a @Job marker, for example server/workers/mirror.py is the job \"mirror\". Add that worker or fix the name.";

    pub(super) fn check<'a>(
        routes: impl Iterator<Item = (&'a str, &'a Route)>,
        jobs: &[DeclaredJob],
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let known: BTreeSet<&str> = jobs.iter().map(DeclaredJob::name).collect();
        let routes: Vec<(&str, &Route)> = routes.collect();
        let named = routes.iter().copied().flat_map(Self::named_in);
        diagnostics.extend(Self::refusals(named, &known));
        diagnostics.extend(JobInputCheck::refusals(&routes, jobs));
    }

    fn named_in<'a>(
        (path, route): (&'a str, &'a Route),
    ) -> impl Iterator<Item = (&'a str, &'a str)> {
        Self::named(route).map(move |name| (path, name))
    }

    fn refusals<'a>(
        named: impl Iterator<Item = (&'a str, &'a str)>,
        known: &BTreeSet<&str>,
    ) -> Vec<Diagnostic> {
        named
            .filter(|(_, name)| !known.contains(name))
            .map(|(path, name)| Self::unknown(path, name))
            .collect()
    }

    fn named(route: &Route) -> impl Iterator<Item = &str> {
        let markers = [
            route.starts_job.as_deref(),
            route.stops_job.as_deref(),
            route.clears_jobs.as_deref(),
        ];
        let parameters = route
            .parameters
            .iter()
            .filter(|parameter| parameter.source == ParameterSource::Jobs)
            .map(|parameter| parameter.name.as_str());
        markers.into_iter().flatten().chain(parameters)
    }

    fn unknown(path: &str, name: &str) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(Self::CODE),
            format!(
                "'{path}' names the job '{name}', but no worker in server/workers declares @Job with that name"
            ),
            Some(String::from(Self::HELP)),
            None,
        )
    }
}
