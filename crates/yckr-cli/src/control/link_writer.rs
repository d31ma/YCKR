use crate::utils::{StandardOutput, TerminalLine};
use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

pub(crate) struct LinkWriter {
    sender: Sender<String>,
    stopping: Arc<AtomicBool>,
}

impl LinkWriter {
    const PIECE_BYTES: usize = 4_096;
    const LINE_END: u8 = b'\n';
    const CLOSED: &'static str = "the link to the launcher is closed";

    pub(crate) fn standard_output() -> io::Result<Self> {
        Ok(Self::spawn(StandardOutput::copy()?))
    }

    pub(crate) fn spawn(writer: impl Write + Send + 'static) -> Self {
        let (sender, receiver) = channel();
        let stopping = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&stopping);
        std::thread::spawn(move || Self::drain(writer, &receiver, &seen));
        Self { sender, stopping }
    }

    #[cfg(test)]
    pub(crate) fn capture() -> (Self, Receiver<String>) {
        let (sender, receiver) = channel();
        let stopping = Arc::new(AtomicBool::new(false));
        (Self { sender, stopping }, receiver)
    }

    pub(crate) fn stopping(&self) {
        self.stopping.store(true, Ordering::SeqCst);
    }

    pub(crate) fn send(&self, line: String) -> io::Result<()> {
        self.sender
            .send(line)
            .map_err(|_closed| io::Error::new(io::ErrorKind::BrokenPipe, Self::CLOSED))
    }

    fn drain(mut writer: impl Write, receiver: &Receiver<String>, stopping: &AtomicBool) {
        let failure = receiver
            .iter()
            .find_map(|line| Self::write_line(&mut writer, line).err());
        let expected = Self::expected(failure.as_ref(), stopping.load(Ordering::SeqCst));
        Self::report(failure.as_ref(), expected);
    }

    fn expected(failure: Option<&io::Error>, stopping: bool) -> bool {
        let broken_pipe = failure.map(io::Error::kind) == Some(io::ErrorKind::BrokenPipe);
        broken_pipe && stopping
    }

    fn write_line(writer: &mut impl Write, line: String) -> io::Result<()> {
        let mut bytes = line.into_bytes();
        bytes.push(Self::LINE_END);
        bytes
            .chunks(Self::PIECE_BYTES)
            .try_for_each(|piece| writer.write_all(piece))?;
        writer.flush()
    }

    fn report(failure: Option<&io::Error>, expected: bool) {
        if expected {
            return;
        }
        if let Some(error) = failure {
            TerminalLine::error(&format!(
                "yckr link: writing to the launcher failed: {error}"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LinkWriter;
    use std::io::{self, Write};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Recorder {
        writes: Arc<Mutex<Vec<Vec<u8>>>>,
        fail: bool,
    }

    impl Write for Recorder {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.writes
                .lock()
                .map_err(|_poisoned| io::Error::other("poisoned"))?
                .push(bytes.to_vec());
            self.result(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Recorder {
        fn result(&self, count: usize) -> io::Result<usize> {
            if self.fail {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"));
            }
            Ok(count)
        }

        fn writes(&self) -> Vec<Vec<u8>> {
            self.writes
                .lock()
                .map(|writes| writes.clone())
                .unwrap_or_default()
        }
    }

    #[test]
    fn a_long_line_is_written_in_pieces_of_at_most_four_kibibytes_and_ends_with_a_line_feed() {
        let mut recorder = Recorder::default();
        let line = "x".repeat(10_000);
        LinkWriter::write_line(&mut recorder, line).unwrap_or_else(|_| unreachable!());
        let writes = recorder.writes();
        let joined: Vec<u8> = writes.concat();
        assert_eq!(writes.len(), 3);
        assert!(writes.iter().all(|piece| piece.len() <= 4_096));
        assert_eq!(joined.len(), 10_001);
        assert_eq!(joined.last(), Some(&b'\n'));
        assert!(!joined.contains(&b'\r'));
    }

    #[test]
    fn a_failed_write_stops_the_writer_after_the_first_attempt() {
        let recorder = Recorder {
            fail: true,
            ..Recorder::default()
        };
        let (sender, receiver) = channel();
        sender
            .send(String::from("first"))
            .unwrap_or_else(|_| unreachable!());
        sender
            .send(String::from("second"))
            .unwrap_or_else(|_| unreachable!());
        LinkWriter::drain(recorder.clone(), &receiver, &AtomicBool::new(false));
        assert_eq!(recorder.writes(), vec![b"first\n".to_vec()]);
    }

    #[test]
    fn a_broken_pipe_after_the_stop_began_is_expected() {
        let broken = io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed");
        assert!(LinkWriter::expected(Some(&broken), true));
    }

    #[test]
    fn a_broken_pipe_before_the_stop_is_not_expected() {
        let broken = io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed");
        assert!(!LinkWriter::expected(Some(&broken), false));
    }

    #[test]
    fn another_failure_after_the_stop_began_is_not_expected() {
        let other = io::Error::other("disk full");
        assert!(!LinkWriter::expected(Some(&other), true));
    }

    #[test]
    fn stopping_is_remembered_by_the_writer() {
        let (writer, _receiver) = LinkWriter::capture();
        writer.stopping();
        assert!(writer.stopping.load(Ordering::SeqCst));
    }

    #[test]
    fn a_send_after_the_writer_stopped_is_an_error() {
        let (sender, receiver) = channel::<String>();
        drop(receiver);
        let writer = LinkWriter {
            sender,
            stopping: Arc::new(AtomicBool::new(false)),
        };
        let sent = writer.send(String::from("late"));
        assert_eq!(
            sent.map_err(|error| error.kind()),
            Err(io::ErrorKind::BrokenPipe)
        );
    }
}
