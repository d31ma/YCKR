use crate::cli_failure::CliFailure;
use crate::coverage_gate::CoverageGate;
use crate::test_output::TestOutput;
use std::path::Path;
use yckr_core::failure::Failure;
use yckr_source::method_coverage::RecordedCalls;

pub struct TestResults {
    passed: usize,
    failed: usize,
    calls: RecordedCalls,
    output: TestOutput,
}

impl TestResults {
    const BACKEND_COMMAND: &'static str = "yckr --k";
    const CLIENT_HINT: &'static str = "Fix the reported cases.";

    #[must_use]
    pub fn new(output: TestOutput) -> Self {
        Self {
            passed: 0,
            failed: 0,
            calls: RecordedCalls::default(),
            output,
        }
    }

    pub fn add_unit(&mut self, realm: &str, language: &str, answered: bool) {
        self.calls.add_unit(realm, language, answered);
    }

    pub fn unit_failed(&mut self, portable: &str, message: &str) {
        self.failed += 1;
        self.output.failure(&format!("FAIL {portable}: {message}"));
    }

    pub fn add_calls(&mut self, realm: &str, case: &str, called: &[String]) {
        self.calls.add(realm, case, called);
    }

    pub fn record(&mut self, unit: &str, name: &str, passed: bool, error: Option<&str>) {
        if passed {
            self.passed += 1;
            self.output.line(&format!("  ok  {unit}.{name}"));
            return;
        }
        self.failed += 1;
        let reason = error.unwrap_or("failed");
        self.output
            .failure(&format!("FAIL {unit}.{name}: {reason}"));
    }

    pub fn preview_calls(self) -> Result<RecordedCalls, Failure> {
        if self.failed == 0 {
            return Ok(self.calls);
        }
        Err(Self::failed_cases(Self::handler_hint(
            Self::BACKEND_COMMAND,
        )))
    }

    pub fn finish(&self, project: &Path, coverage: bool) -> Result<(), Failure> {
        self.print_summary();
        self.write_record(project)?;
        self.verdict(project, coverage, Self::handler_hint(Self::BACKEND_COMMAND))
    }

    pub fn finish_client(&self, project: &Path, coverage: bool) -> Result<(), Failure> {
        self.print_summary();
        self.write_record(project)?;
        self.verdict(project, coverage, String::from(Self::CLIENT_HINT))
    }

    pub fn report(&self, project: &Path, coverage: bool, product: &str) -> Result<(), Failure> {
        self.print_summary();
        self.verdict(project, coverage, Self::handler_hint(product))
    }

    fn write_record(&self, project: &Path) -> Result<(), Failure> {
        let mut calls = self.calls.clone();
        calls.set_successful(self.failed == 0);
        calls.write(project)
    }

    fn print_summary(&self) {
        println!("{} passed, {} failed.", self.passed, self.failed);
    }

    fn verdict(&self, project: &Path, coverage: bool, hint: String) -> Result<(), Failure> {
        let uncovered = CoverageGate::print_test_report(project, self.calls.clone(), coverage)?;
        match (self.failed == 0, uncovered) {
            (true, false) => Ok(()),
            (true, true) => Err(CliFailure::create(
                2022,
                "One or more public methods of an annotated class were not called by a test case.",
                "Call each listed method from a test* case, or drop the class-level annotation.",
            )),
            (false, _) => Err(Self::failed_cases(hint)),
        }
    }

    fn handler_hint(product: &str) -> String {
        format!(
            "Fix the reported cases, or run one unit with {product} handler invoke for its full output."
        )
    }

    fn failed_cases(hint: String) -> Failure {
        CliFailure::create(2020, "One or more test cases failed.", hint)
    }
}
