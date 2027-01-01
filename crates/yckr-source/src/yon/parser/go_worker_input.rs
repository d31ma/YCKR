use super::Input;
use crate::Failure;
use yckr_core::failure::{diagnostic, source_span};
use yckr_core::plan::{ParameterSource, RouteParameter};

pub(super) struct GoWorkerInput;

impl GoWorkerInput {
    const LANGUAGE: &'static str = "go";
    const CODE: u16 = 2015;
    const MESSAGE: &'static str = "A Go job worker that declares Needs takes one parameter in POST: the model, which is the job input, or the request. It cannot take both, and it cannot take two models";
    const HELP: &'static str = "To read the job input, take the model alone, for example `func (worker *Handler) POST(mirror Mirror)`. Put other values that the job needs into the model.";

    pub(super) fn check(
        input: &Input<'_>,
        start: usize,
        parameters: &[RouteParameter],
    ) -> Result<(), Failure> {
        let job = [input.extension == Self::LANGUAGE, input.job] == [true, true];
        let refused = [job, Self::unmarked(parameters) > 1] == [true, true];
        (!refused)
            .then_some(())
            .ok_or_else(|| Self::failure(input, start))
    }

    fn unmarked(parameters: &[RouteParameter]) -> usize {
        parameters
            .iter()
            .filter(|parameter| parameter.source == ParameterSource::Request)
            .count()
    }

    fn failure(input: &Input<'_>, start: usize) -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(Self::CODE),
            Self::MESSAGE,
            Some(String::from(Self::HELP)),
            source_span(&input.path.to_string_lossy(), start, start + 1),
        ))
        .counted_in(input.source)
    }
}
