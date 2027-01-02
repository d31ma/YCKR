use super::{Declaration, Input};
use crate::Failure;
use crate::yon::CSharpTask;
use yckr_core::job_rule::JobRule;

pub(super) struct JobMarker;

impl JobMarker {
    const STARTS: &'static str = "startsjob";
    const STOPS: &'static str = "stopsjob";
    const CLEARS: &'static str = "clearsjobs";
    const NAME: &'static str = "@StartsJob, @StopsJob and @ClearsJobs take the name of a job in server/workers, written in quotes, with only lowercase letters and digits, for example @StartsJob(\"mirror\")";
    const PLACE: &'static str = "@StartsJob, @StopsJob and @ClearsJobs belong on a @PostRoute, @PutRoute, @PatchRoute or @DeleteRoute method, because they change the jobs. Remove the job marker or change the route annotation";
    const SEVERAL: &'static str = "A method starts a job, stops a job or clears finished jobs. Keep only one of @StartsJob, @StopsJob and @ClearsJobs";
    const STARTER_RETURNS: &'static str = "A @StartsJob method returns the input of the job: one model that the job's POST method takes. Change the return type";
    const STOPPER_RETURNS: &'static str =
        "A @StopsJob method returns the job id as text. Change the return type to text";

    pub(super) fn is_name(name: &str) -> bool {
        [Self::STARTS, Self::STOPS, Self::CLEARS].contains(&name)
    }

    pub(super) fn starts(
        input: &Input<'_>,
        declaration: &Declaration,
    ) -> Result<Option<String>, Failure> {
        Self::read(input, declaration, Self::STARTS)
    }

    pub(super) fn stops(
        input: &Input<'_>,
        declaration: &Declaration,
    ) -> Result<Option<String>, Failure> {
        Self::read(input, declaration, Self::STOPS)
    }

    pub(super) fn clears(
        input: &Input<'_>,
        declaration: &Declaration,
    ) -> Result<Option<String>, Failure> {
        Self::read(input, declaration, Self::CLEARS)
    }

    pub(super) fn check(
        input: &Input<'_>,
        start: usize,
        written: &str,
        jobs: [Option<&str>; 3],
        returns: &str,
    ) -> Result<(), Failure> {
        let [starts, stops, _] = jobs;
        Self::check_place(input, start, written, jobs)?;
        Self::refuse_unless(
            jobs.iter().flatten().count() <= 1,
            input,
            start,
            Self::SEVERAL,
        )?;
        Self::check_starter(input, start, starts, returns)?;
        Self::check_stopper(input, start, stops, returns)
    }

    fn check_place(
        input: &Input<'_>,
        start: usize,
        written: &str,
        jobs: [Option<&str>; 3],
    ) -> Result<(), Failure> {
        if jobs == [None; 3] {
            return Ok(());
        }
        Self::refuse_unless(JobRule::VERBS.contains(&written), input, start, Self::PLACE)
    }

    fn check_starter(
        input: &Input<'_>,
        start: usize,
        starts: Option<&str>,
        returns: &str,
    ) -> Result<(), Failure> {
        starts.map_or(Ok(()), |_| {
            Self::refuse_unless(
                JobRule::returns_value(returns),
                input,
                start,
                Self::STARTER_RETURNS,
            )
        })
    }

    fn check_stopper(
        input: &Input<'_>,
        start: usize,
        stops: Option<&str>,
        returns: &str,
    ) -> Result<(), Failure> {
        stops.map_or(Ok(()), |_| {
            Self::refuse_unless(
                JobRule::returns_text(CSharpTask::result(input.extension, returns.trim())),
                input,
                start,
                Self::STOPPER_RETURNS,
            )
        })
    }

    fn read(
        input: &Input<'_>,
        declaration: &Declaration,
        name: &str,
    ) -> Result<Option<String>, Failure> {
        declaration
            .annotations
            .iter()
            .find(|annotation| annotation.name == name)
            .map(|annotation| {
                JobRule::job_name(&annotation.arguments)
                    .ok_or_else(|| input.failure(annotation.span.start, Self::NAME))
            })
            .transpose()
    }

    fn refuse_unless(
        allowed: bool,
        input: &Input<'_>,
        at: usize,
        message: &str,
    ) -> Result<(), Failure> {
        allowed
            .then_some(())
            .ok_or_else(|| input.failure(at, message))
    }
}
