use std::io::{self, Write};
use std::sync::Mutex;

pub struct TerminalLine {
    target: Mutex<Box<dyn Write + Send>>,
}

impl TerminalLine {
    const LINE_END: u8 = b'\n';

    pub fn standard_error() -> Self {
        Self::to(Box::new(io::stderr()))
    }

    pub fn to(target: Box<dyn Write + Send>) -> Self {
        Self {
            target: Mutex::new(target),
        }
    }

    pub fn write(&self, text: &str) {
        let bytes = Self::bytes(text);
        let _written = self
            .target
            .lock()
            .map(|mut target| Self::send(&mut **target, &bytes));
    }

    fn bytes(text: &str) -> Vec<u8> {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(Self::LINE_END);
        bytes
    }

    fn send(target: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        target.write_all(bytes)?;
        target.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::TerminalLine;
    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Recorder {
        writes: Arc<Mutex<Vec<Vec<u8>>>>,
    }

    impl Write for Recorder {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.writes
                .lock()
                .map_err(|_poisoned| io::Error::other("poisoned"))?
                .push(bytes.to_vec());
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_line_and_its_line_feed_go_out_in_one_write_call() {
        let recorder = Recorder::default();
        let line = TerminalLine::to(Box::new(recorder.clone()));
        line.write("yckr: kwyckr ready at http://127.0.0.1:3000");
        let writes = recorder
            .writes
            .lock()
            .map(|w| w.clone())
            .unwrap_or_default();
        assert_eq!(
            writes,
            vec![b"yckr: kwyckr ready at http://127.0.0.1:3000\n".to_vec()]
        );
    }
}
