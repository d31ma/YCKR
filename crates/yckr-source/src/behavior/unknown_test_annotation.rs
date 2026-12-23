use crate::Failure;
use crate::annotation_rules::AnnotationRulesExt as _;
use yckr_core::annotation_rule::AnnotationRules;
use yckr_core::behavior_input::Input;

pub(super) struct UnknownTestAnnotation;

impl UnknownTestAnnotation {
    const TESTS_FOLDER: &'static str = "server/tests";

    pub(super) fn refuse(input: &Input<'_>, at: usize, name: &str) -> Result<(), Failure> {
        let refused = [
            input.path.starts_with(Self::TESTS_FOLDER),
            Self::starts_its_line(input, at),
            !name.is_empty(),
            AnnotationRules::find(name).is_none(),
        ] == [true; 4];
        if refused {
            return Err(input.failure(at, Self::message(input, at, name)));
        }
        Ok(())
    }

    fn starts_its_line(input: &Input<'_>, at: usize) -> bool {
        let before = input.code.get(..at).unwrap_or("");
        before
            .rsplit('\n')
            .next()
            .is_some_and(|start| start.trim().is_empty())
    }

    fn message(input: &Input<'_>, at: usize, name: &str) -> String {
        let before = input.code.get(..at).unwrap_or("");
        let line = before.matches('\n').count() + 1;
        format!(
            "Line {line}: '@{name}' is not a yckr annotation. A test class uses @Test, @TestSettings, @UseProfiles, @Fake and @ValueSource, for example @ValueSource([[\"a\", 1]]) to run one test method with several inputs"
        )
    }
}
