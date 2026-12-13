use std::io::{self, Write};

pub struct TerminalLine;

impl TerminalLine {
    const LINE_END: u8 = b'\n';

    pub fn error(text: &str) {
        let _written = Self::write(&mut io::stderr(), text);
    }

    pub fn write(target: &mut dyn Write, text: &str) -> io::Result<()> {
        target.write_all(&Self::bytes(text))?;
        target.flush()
    }

    fn bytes(text: &str) -> Vec<u8> {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(Self::LINE_END);
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::TerminalLine;
    use std::io::{self, Write};

    #[derive(Default)]
    struct Recorder {
        writes: Vec<Vec<u8>>,
    }

    impl Write for Recorder {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.writes.push(bytes.to_vec());
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_line_and_its_line_feed_go_out_in_one_write_call() {
        let mut recorder = Recorder::default();
        TerminalLine::write(&mut recorder, "kwyckr ready").unwrap_or_else(|_| unreachable!());
        assert_eq!(recorder.writes, vec![b"kwyckr ready\n".to_vec()]);
    }
}
