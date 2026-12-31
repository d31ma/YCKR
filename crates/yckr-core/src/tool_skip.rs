use crate::test_profile::TestProfile;
use std::path::Path;

pub struct ToolSkip;

impl ToolSkip {
    const AREA: &'static str = "units";

    pub fn report(program: &str) {
        let start = std::env::current_dir().unwrap_or_default();
        Self::report_from(program, &start);
    }

    fn report_from(program: &str, start: &Path) {
        Self::refuse_required(program, start);
        eprintln!("skipping: {program} is unavailable");
    }

    fn refuse_required(program: &str, start: &Path) {
        let profile = TestProfile::load(start).unwrap_or_else(|error| panic!("{error}"));
        assert!(
            !profile.require_toolchains(Self::AREA),
            "{program} is unavailable, but test.require.toolchains.{} is true, so this test must run instead of skipping",
            Self::AREA
        );
    }
}

#[cfg(test)]
mod tests {
    use super::ToolSkip;

    fn report_with(profile: &str) {
        let root = tempfile::tempdir().unwrap_or_else(|error| panic!("root: {error}"));
        std::fs::write(root.path().join("application.test.json"), profile)
            .unwrap_or_else(|error| panic!("profile: {error}"));
        ToolSkip::report_from("lua", root.path());
    }

    #[test]
    #[should_panic(expected = "lua is unavailable, but test.require.toolchains.units is true")]
    fn a_missing_tool_is_refused_when_the_profile_requires_it() {
        report_with(r#"{"test":{"require":{"toolchains":{"units":true}}}}"#);
    }

    #[test]
    fn a_missing_tool_is_skipped_when_the_profile_does_not_require_it() {
        report_with(r#"{"test":{"require":{"toolchains":{"units":false}}}}"#);
    }
}
