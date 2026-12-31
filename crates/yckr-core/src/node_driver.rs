mod exit_hang;
mod node_failure;

use crate::external_command::{ToolError, ToolOutput};
use exit_hang::ExitHang;
use node_failure::NodeFailure;
use std::process::{Output, Stdio};
use std::time::Duration;

pub struct NodeDriver;

impl NodeDriver {
    pub const DEADLINE: Duration = Duration::from_mins(2);
    const PROBE_DEADLINE: Duration = Duration::from_secs(30);
    const OUTPUT_BYTES: usize = 64 * 1_024 * 1_024;

    pub fn command() -> std::process::Command {
        let mut command = std::process::Command::new("node");
        command.stdin(Stdio::null());
        command
    }

    pub fn async_command() -> tokio::process::Command {
        let mut command = tokio::process::Command::new("node");
        command.stdin(Stdio::null());
        command
    }

    pub fn available() -> bool {
        let found = Self::output_within(Self::command().arg("--version"), Self::PROBE_DEADLINE)
            .is_ok_and(|output| output.status.success());
        assert!(
            found || !Self::in_continuous_integration(),
            "node is installed in CI, so this test must run there instead of skipping"
        );
        if !found {
            crate::tool_skip::ToolSkip::report("node");
        }
        found
    }

    fn in_continuous_integration() -> bool {
        let start = std::env::current_dir().unwrap_or_default();
        crate::test_profile::TestProfile::load(&start)
            .unwrap_or_else(|error| panic!("{error}"))
            .is_ci()
    }

    pub fn output(command: &mut std::process::Command) -> Result<Output, NodeFailure> {
        Self::output_within(command, Self::DEADLINE)
    }

    pub fn output_within(
        command: &mut std::process::Command,
        deadline: Duration,
    ) -> Result<Output, NodeFailure> {
        command.stdin(Stdio::null());
        let description = NodeFailure::describe(command);
        let mut retry = ExitHang::copy(command);
        let first = crate::external_command::run_sync(command, deadline, Self::OUTPUT_BYTES);
        let result = match first {
            Err(error) if ExitHang::seen(&error) => {
                ExitHang::announce(&description);
                crate::external_command::run_sync(&mut retry, deadline, Self::OUTPUT_BYTES)
                    .map_err(|error| (error, true))
            }
            Ok(output) if ExitHang::crashed(&output) => {
                ExitHang::announce_crash(&description);
                crate::external_command::run_sync(&mut retry, deadline, Self::OUTPUT_BYTES)
                    .map_err(|error| (error, true))
            }
            other => other.map_err(|error| (error, false)),
        };
        Self::settled(result, &description, deadline)
    }

    pub async fn run(command: &mut tokio::process::Command) -> Result<Output, NodeFailure> {
        Self::run_within(command, Self::DEADLINE).await
    }

    pub async fn run_within(
        command: &mut tokio::process::Command,
        deadline: Duration,
    ) -> Result<Output, NodeFailure> {
        command.stdin(Stdio::null());
        let description = NodeFailure::describe(command.as_std());
        let mut retry = tokio::process::Command::from(ExitHang::copy(command.as_std()));
        let first = crate::external_command::run(command, deadline, Self::OUTPUT_BYTES).await;
        let result = match first {
            Err(error) if ExitHang::seen(&error) => {
                ExitHang::announce(&description);
                crate::external_command::run(&mut retry, deadline, Self::OUTPUT_BYTES)
                    .await
                    .map_err(|error| (error, true))
            }
            Ok(output) if ExitHang::crashed(&output) => {
                ExitHang::announce_crash(&description);
                crate::external_command::run(&mut retry, deadline, Self::OUTPUT_BYTES)
                    .await
                    .map_err(|error| (error, true))
            }
            other => other.map_err(|error| (error, false)),
        };
        Self::settled(result, &description, deadline)
    }

    fn settled(
        result: Result<ToolOutput, (ToolError, bool)>,
        description: &str,
        deadline: Duration,
    ) -> Result<Output, NodeFailure> {
        result
            .map(Self::finished)
            .map_err(|(error, retried)| NodeFailure::new(description, deadline, error, retried))
    }

    fn finished(output: ToolOutput) -> Output {
        Output {
            status: output.status,
            stdout: output.stdout,
            stderr: output.stderr,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::{NodeDriver, NodeFailure, Output};
    use std::path::PathBuf;
    use std::time::Duration;

    #[test]
    fn a_driver_that_never_exits_fails_with_its_output_so_far() {
        if !NodeDriver::available() {
            return;
        }
        let (deadline, failure) = Drivers::failure_after_output(Drivers::NEVER_EXITS);
        assert_eq!(
            failure.stdout_before_deadline(),
            Some("report printed\n".as_bytes())
        );
        let message = failure.to_string();
        let limit = format!("did not finish within {} seconds", deadline.as_secs());
        assert!(message.contains(&limit), "{message}");
        assert!(message.contains("report printed"), "{message}");
        assert!(!message.contains("one retry"), "{message}");
    }

    struct Drivers;

    impl Drivers {
        const DEADLINES: [Duration; 5] = [
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(8),
            Duration::from_secs(16),
            Duration::from_secs(32),
        ];
        const NEVER_EXITS: &str = "console.log('report printed'); setInterval(() => {}, 1000)";
        const ALWAYS_HANGS_AFTER_ITS_REPORT: &str =
            "console.log('[1]'); setInterval(() => {}, 1000)";
        const HANGS_ONCE_AFTER_ITS_REPORT: &str = "const fs = require('node:fs')\n\
             const firstRun = process.argv.at(-1)\n\
             console.log(JSON.stringify({ report: 'printed' }))\n\
             if (fs.existsSync(firstRun)) process.exit(0)\n\
             fs.writeFileSync(firstRun, '')\n\
             setInterval(() => {}, 1000)";

        fn failure_after_output(script: &str) -> (Duration, NodeFailure) {
            Self::DEADLINES
                .into_iter()
                .map(|deadline| (deadline, Self::failure_within(script, deadline)))
                .find(|(_, failure)| Self::has_output(failure))
                .expect("a failure keeps the output that the driver printed before its deadline")
        }

        fn failure_within(script: &str, deadline: Duration) -> NodeFailure {
            NodeDriver::output_within(NodeDriver::command().args(["--eval", script]), deadline)
                .expect_err("a driver that never exits must fail")
        }

        fn has_output(failure: &NodeFailure) -> bool {
            failure
                .stdout_before_deadline()
                .is_some_and(|stdout| !stdout.is_empty())
        }

        fn fresh_first_run() -> (tempfile::TempDir, PathBuf) {
            let folder = tempfile::tempdir().expect("folder");
            let first_run = folder.path().join("first-run");
            (folder, first_run)
        }

        fn output_after_one_hang(deadline: Duration) -> Option<Output> {
            let (_folder, first_run) = Self::fresh_first_run();
            let output = NodeDriver::output_within(
                NodeDriver::command()
                    .args(["--eval", Self::HANGS_ONCE_AFTER_ITS_REPORT])
                    .arg(&first_run),
                deadline,
            );
            output.ok().filter(|_| first_run.exists())
        }

        async fn async_output_after_one_hang(deadline: Duration) -> Option<Output> {
            let (_folder, first_run) = Self::fresh_first_run();
            let mut command = NodeDriver::async_command();
            command
                .args(["--eval", Self::HANGS_ONCE_AFTER_ITS_REPORT])
                .arg(&first_run);
            let output = NodeDriver::run_within(&mut command, deadline).await;
            output.ok().filter(|_| first_run.exists())
        }

        async fn first_async_output_after_one_hang() -> Option<Output> {
            for deadline in Self::DEADLINES {
                let output = Self::async_output_after_one_hang(deadline).await;
                if output.is_some() {
                    return output;
                }
            }
            None
        }
    }

    #[test]
    fn a_driver_that_hangs_after_its_report_runs_once_more() {
        if !NodeDriver::available() {
            return;
        }
        let output = Drivers::DEADLINES
            .into_iter()
            .find_map(Drivers::output_after_one_hang)
            .expect("the second run exits");
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "{\"report\":\"printed\"}\n"
        );
    }

    #[tokio::test]
    async fn an_async_driver_that_hangs_after_its_report_runs_once_more() {
        if !NodeDriver::available() {
            return;
        }
        let output = Drivers::first_async_output_after_one_hang()
            .await
            .expect("the second run exits");
        assert!(output.status.success());
    }

    #[test]
    fn a_driver_that_always_hangs_after_its_report_gets_only_one_retry() {
        if !NodeDriver::available() {
            return;
        }
        let (_, failure) = Drivers::failure_after_output(Drivers::ALWAYS_HANGS_AFTER_ITS_REPORT);
        let message = failure.to_string();
        assert!(message.contains("this was its one retry"), "{message}");
        assert_eq!(failure.stdout_before_deadline(), Some("[1]\n".as_bytes()));
    }

    #[test]
    fn a_driver_cannot_wait_for_input() {
        if !NodeDriver::available() {
            return;
        }
        let output = NodeDriver::output(NodeDriver::command().args([
            "--eval",
            "let read = 0; process.stdin.on('data', (part) => { read += part.length }); process.stdin.on('end', () => console.log(read))",
        ]))
        .expect("stdin is closed, so the driver ends");
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "0");
    }

    #[tokio::test]
    async fn an_async_driver_reports_a_missing_program_clearly() {
        let mut command = NodeDriver::async_command();
        command
            .arg("--version")
            .current_dir("/yckr-folder-that-does-not-exist");
        let failure = NodeDriver::run(&mut command)
            .await
            .expect_err("a missing folder cannot start");
        let message = failure.to_string();
        assert!(message.starts_with("`node --version` in "), "{message}");
        assert!(message.contains("cannot spawn tool"), "{message}");
        assert!(failure.stdout_before_deadline().is_none());
    }
}
