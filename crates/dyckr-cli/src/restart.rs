use std::io::Write as _;
use std::path::Path;
use std::process::Command;
use yckr_core::failure::Failure;
use yckr_source::tool_restart::ToolRestart;

pub struct SelfRestart;

impl SelfRestart {
    const FAILURE_CODE: u16 = 1321;

    #[must_use]
    pub fn replace_process(tool_restart: &ToolRestart) -> Failure {
        println!("{}", ToolRestart::RESTART_MESSAGE);
        let _flush_result = std::io::stdout().flush();
        let program = Self::program_name(tool_restart.executable());
        let mut command = Command::new(tool_restart.executable());
        command.args(std::env::args_os().skip(1));
        Self::run_new_process(command, &program)
    }

    #[cfg(unix)]
    fn run_new_process(mut command: Command, program: &str) -> Failure {
        use std::os::unix::process::CommandExt as _;
        Self::failure(&command.exec(), program)
    }

    #[cfg(not(unix))]
    fn run_new_process(mut command: Command, program: &str) -> Failure {
        match command.status() {
            Ok(status) => std::process::exit(status.code().unwrap_or(1)),
            Err(error) => Self::failure(&error, program),
        }
    }

    fn program_name(executable: &Path) -> String {
        executable
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn failure(error: &std::io::Error, program: &str) -> Failure {
        crate::CliFailure::create(
            Self::FAILURE_CODE,
            format!("Tachyon was updated on disk, but the new version cannot start: {error}."),
            format!("Rebuild {program} and start the preview again."),
        )
    }
}
