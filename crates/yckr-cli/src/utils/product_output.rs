use super::TerminalLine;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct ProductOutput;

impl ProductOutput {
    #[must_use]
    pub fn writer() -> Box<dyn Write + Send> {
        Self::chosen(Self::linked())
    }

    pub fn line(text: &str) {
        let mut writer = Self::writer();
        let _written = TerminalLine::write(&mut writer, text);
    }

    pub(crate) fn link() {
        Self::state().store(true, Ordering::SeqCst);
    }

    pub(crate) fn linked() -> bool {
        Self::state().load(Ordering::SeqCst)
    }

    fn chosen(linked: bool) -> Box<dyn Write + Send> {
        if linked {
            return Box::new(io::stderr());
        }
        Box::new(io::stdout())
    }

    fn state() -> &'static AtomicBool {
        static LINKED: AtomicBool = AtomicBool::new(false);
        &LINKED
    }
}

#[cfg(test)]
mod tests {
    use super::ProductOutput;

    #[test]
    fn the_output_is_standard_output_until_the_link_starts_and_stays_switched() {
        let before = ProductOutput::linked();
        ProductOutput::link();
        let after = ProductOutput::linked();
        ProductOutput::link();
        assert!(!before);
        assert!(after);
        assert!(ProductOutput::linked());
    }
}
