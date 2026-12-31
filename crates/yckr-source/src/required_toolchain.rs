use std::path::Path;
use yckr_core::test_profile::TestProfile;
use yckr_core::tool_skip::ToolSkip;

pub(crate) struct RequiredToolchain;

impl RequiredToolchain {
    pub(crate) fn checked(program: &str, found: bool) -> bool {
        Self::refuse_in_ci(program, found);
        Self::report_skip(program, found);
        found
    }

    fn refuse_in_ci(program: &str, found: bool) {
        assert!(
            found || !Self::is_ci(),
            "{program} is unavailable, but test.ci is true, so this test must run instead of skipping"
        );
    }

    fn is_ci() -> bool {
        TestProfile::load(Path::new(env!("CARGO_MANIFEST_DIR")))
            .unwrap_or_else(|error| panic!("{error}"))
            .is_ci()
    }

    fn report_skip(program: &str, found: bool) {
        if !found {
            ToolSkip::report(program);
        }
    }
}
