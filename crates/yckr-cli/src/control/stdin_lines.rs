use super::input_line::InputLine;
use std::io::{self, BufRead, Read as _};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use yckr_contracts::LauncherLine;

pub(crate) struct StdinLines;

impl StdinLines {
    const LIMIT_WITH_LINE_END: u64 = LauncherLine::MAX_LINE_BYTES as u64 + 2;
    const LINE_END: u8 = b'\n';

    pub(crate) fn spawn() -> UnboundedReceiver<InputLine> {
        let (sender, receiver) = unbounded_channel();
        std::thread::spawn(move || Self::forward(&mut io::stdin().lock(), &sender));
        receiver
    }

    fn forward(reader: &mut impl BufRead, sender: &UnboundedSender<InputLine>) {
        while Self::delivered(Self::next(reader), sender) {}
    }

    fn delivered(line: InputLine, sender: &UnboundedSender<InputLine>) -> bool {
        let more = line != InputLine::Ended;
        [sender.send(line).is_ok(), more] == [true, true]
    }

    fn next(reader: &mut impl BufRead) -> InputLine {
        let mut bytes = Vec::new();
        let read = reader
            .by_ref()
            .take(Self::LIMIT_WITH_LINE_END)
            .read_until(Self::LINE_END, &mut bytes);
        let line = Self::kept(Self::is_complete(&bytes), &bytes, reader);
        Self::unless_ended(read.unwrap_or(0), line)
    }

    fn is_complete(bytes: &[u8]) -> bool {
        let ended = bytes.last() == Some(&Self::LINE_END);
        let short = (bytes.len() as u64) < Self::LIMIT_WITH_LINE_END;
        [ended, short].contains(&true)
    }

    fn kept(complete: bool, bytes: &[u8], reader: &mut impl BufRead) -> InputLine {
        if complete {
            return InputLine::Text(Self::text(bytes));
        }
        Self::skipped(reader)
    }

    fn unless_ended(count: usize, line: InputLine) -> InputLine {
        if count == 0 {
            return InputLine::Ended;
        }
        line
    }

    fn skipped(reader: &mut impl BufRead) -> InputLine {
        let _skipped = reader.skip_until(Self::LINE_END);
        InputLine::TooLong
    }

    fn text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes)
            .trim_end_matches(['\r', '\n'])
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::StdinLines;
    use crate::control::input_line::InputLine;
    use std::io::Cursor;
    use tokio::sync::mpsc::unbounded_channel;
    use yckr_contracts::LauncherLine;

    fn lines(input: &[u8]) -> Vec<InputLine> {
        let (sender, mut receiver) = unbounded_channel();
        StdinLines::forward(&mut Cursor::new(input.to_vec()), &sender);
        drop(sender);
        let mut found = Vec::new();
        while let Ok(line) = receiver.try_recv() {
            found.push(line);
        }
        found
    }

    #[test]
    fn a_carriage_return_before_the_line_end_is_dropped() {
        assert_eq!(
            lines(b"first\r\nsecond\n"),
            vec![
                InputLine::Text(String::from("first")),
                InputLine::Text(String::from("second")),
                InputLine::Ended
            ]
        );
    }

    #[test]
    fn a_line_over_the_limit_is_too_long_and_the_next_line_is_read_whole() {
        let mut input = vec![b'x'; LauncherLine::MAX_LINE_BYTES + 10];
        input.extend_from_slice(b"\nnext\n");
        assert_eq!(
            lines(&input),
            vec![
                InputLine::TooLong,
                InputLine::Text(String::from("next")),
                InputLine::Ended
            ]
        );
    }

    #[test]
    fn a_line_at_the_limit_is_kept_whole() {
        let mut input = vec![b'x'; LauncherLine::MAX_LINE_BYTES];
        input.extend_from_slice(b"\r\n");
        let found = lines(&input);
        assert_eq!(
            found.first(),
            Some(&InputLine::Text("x".repeat(LauncherLine::MAX_LINE_BYTES)))
        );
    }

    #[test]
    fn a_last_line_without_a_line_end_is_still_read() {
        assert_eq!(
            lines(b"last"),
            vec![InputLine::Text(String::from("last")), InputLine::Ended]
        );
    }

    #[test]
    fn the_end_of_input_is_reported_once() {
        assert_eq!(lines(b""), vec![InputLine::Ended]);
    }
}
