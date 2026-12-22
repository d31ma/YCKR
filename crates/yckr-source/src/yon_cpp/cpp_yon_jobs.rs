use super::CppYonRoute;
use crate::Failure;
use crate::tac_cpp::CppAttribute;
use yckr_core::job_rule::JobRule;

pub struct CppYonJobs;

impl CppYonJobs {
    const STARTS: &'static str = "StartsJob";
    const STOPS: &'static str = "StopsJob";
    const CLEARS: &'static str = "ClearsJobs";
    const NAME: &'static str = "[[StartsJob]], [[StopsJob]] and [[ClearsJobs]] take the name of a job in server/workers, written in quotes, with only lowercase letters and digits, for example [[StartsJob(\"mirror\")]]";
    const STARTER_RETURNS: &'static str = "A C++ [[StartsJob]] method returns the input of the job: one model that the job's POST method takes";
    const STOPPER_RETURNS: &'static str =
        "A C++ [[StopsJob]] method returns the job id as text: a std::string";

    pub fn starts(route: &CppYonRoute<'_>) -> Result<Option<String>, Failure> {
        let returns = JobRule::returns_value(&route.member().plain_type());
        Self::read(route, Self::STARTS, returns, Self::STARTER_RETURNS)
    }

    pub fn stops(route: &CppYonRoute<'_>) -> Result<Option<String>, Failure> {
        let returns = JobRule::returns_text(&route.member().plain_type());
        Self::read(route, Self::STOPS, returns, Self::STOPPER_RETURNS)
    }

    pub fn clears(route: &CppYonRoute<'_>) -> Result<Option<String>, Failure> {
        Self::marker(route, Self::CLEARS)
            .map(|marker| Self::job_name(route, marker))
            .transpose()
    }

    fn marker<'a>(route: &'a CppYonRoute<'_>, name: &str) -> Option<&'a CppAttribute> {
        route
            .member()
            .markers
            .iter()
            .find(|marker| marker.name == name)
    }

    fn read(
        route: &CppYonRoute<'_>,
        name: &str,
        returns: bool,
        message: &str,
    ) -> Result<Option<String>, Failure> {
        Self::marker(route, name)
            .map(|marker| Self::job(route, marker, returns, message))
            .transpose()
    }

    fn job(
        route: &CppYonRoute<'_>,
        marker: &CppAttribute,
        returns: bool,
        message: &str,
    ) -> Result<String, Failure> {
        returns
            .then_some(())
            .ok_or_else(|| route.failure(message))?;
        Self::job_name(route, marker)
    }

    fn job_name(route: &CppYonRoute<'_>, marker: &CppAttribute) -> Result<String, Failure> {
        JobRule::job_name(&marker.arguments).ok_or_else(|| route.failure(Self::NAME))
    }
}
