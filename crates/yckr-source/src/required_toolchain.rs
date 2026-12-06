use std::path::Path;
use yckr_core::test_profile::TestProfile;

pub(crate) struct RequiredToolchain;

impl RequiredToolchain {
    const AREA: &'static str = "units";

    pub(crate) fn checked(program: &str, found: bool) -> bool {
        Self::refuse_missing(program, found, Self::required());
        Self::report_skip(program, found);
        found
    }

    fn refuse_missing(program: &str, found: bool, required: bool) {
        assert!(
            found || !required,
            "{program} is unavailable, but test.ci or test.require.toolchains.{} is true, so this test must run instead of skipping",
            Self::AREA
        );
    }

    fn required() -> bool {
        let profile = TestProfile::load(Path::new(env!("CARGO_MANIFEST_DIR")))
            .unwrap_or_else(|error| panic!("{error}"));
        profile.require_toolchains(Self::AREA) || profile.is_ci()
    }

    fn report_skip(program: &str, found: bool) {
        if !found {
            eprintln!("skipping: {program} is unavailable");
        }
    }
}
