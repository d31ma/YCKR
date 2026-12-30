use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceWord {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub code: bool,
}

impl SourceWord {
    #[must_use]
    pub const fn range(self) -> Range<usize> {
        self.start..self.end
    }

    #[must_use]
    pub const fn is_word_byte(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
    }
}
