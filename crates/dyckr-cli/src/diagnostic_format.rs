use clap::ValueEnum;
use std::io::Write as _;
use yckr_core::failure::Failure;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum DiagnosticFormat {
    Human,
    Json,
}

impl DiagnosticFormat {
    pub fn print_failure(self, failure: &Failure) {
        match self {
            Self::Human => eprint!("{failure}"),
            Self::Json => {
                let stderr = std::io::stderr();
                let mut lock = stderr.lock();
                if serde_json::to_writer_pretty(&mut lock, &failure.report()).is_err() {
                    eprint!("{failure}");
                    return;
                }
                let _newline_result = writeln!(lock);
            }
        }
    }
}
