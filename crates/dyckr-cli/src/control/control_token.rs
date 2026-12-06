use crate::CliFailure;
use std::io::BufRead as _;
use yckr_contracts::ControlTokenForm;
use yckr_core::failure::Failure;

pub(crate) struct ControlToken;

impl ControlToken {
    const REFUSED: u16 = 1302;
    const HELP: &'static str =
        "Start it through yckr, which writes the token; it is not meant to be typed by hand.";

    pub(crate) fn read(command: &str) -> Result<String, Failure> {
        let mut line = String::new();
        let read = std::io::stdin().lock().read_line(&mut line);
        let token = line.trim_end_matches(['\r', '\n']).to_owned();
        Self::checked(read.is_ok(), token, command)
    }

    fn checked(read: bool, token: String, command: &str) -> Result<String, Failure> {
        if [read, ControlTokenForm::matches(&token)] == [true, true] {
            return Ok(token);
        }
        Err(CliFailure::create(
            Self::REFUSED,
            format!(
                "{command} --control needs its control token as the first line of standard input."
            ),
            Self::HELP,
        ))
    }
}
