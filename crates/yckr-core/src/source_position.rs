use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourcePosition {
    pub line: usize,
    pub column: usize,
}

impl SourcePosition {
    #[must_use]
    pub fn at(source: &str, offset: usize) -> Option<Self> {
        source.get(..offset).map(Self::after)
    }

    fn after(before: &str) -> Self {
        let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
        Self {
            line: before.matches('\n').count() + 1,
            column: before[line_start..].chars().count() + 1,
        }
    }
}

impl fmt::Display for SourcePosition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.line, self.column)
    }
}

#[cfg(test)]
mod tests {
    use super::SourcePosition;

    fn text(source: &str, offset: usize) -> Option<String> {
        SourcePosition::at(source, offset).map(|position| position.to_string())
    }

    #[test]
    fn the_first_character_is_line_one_column_one() {
        assert_eq!(text("load", 0).as_deref(), Some("1:1"));
        assert_eq!(text("", 0).as_deref(), Some("1:1"));
    }

    #[test]
    fn a_later_line_starts_at_column_one() {
        assert_eq!(text("one\ntwo\n", 4).as_deref(), Some("2:1"));
        assert_eq!(text("one\ntwo\n", 6).as_deref(), Some("2:3"));
        assert_eq!(text("one\ntwo\n", 8).as_deref(), Some("3:1"));
        assert_eq!(text("one\r\ntwo", 5).as_deref(), Some("2:1"));
    }

    #[test]
    fn a_column_counts_characters_and_not_bytes() {
        assert_eq!(text("\u{e9}\u{e9}x", 4).as_deref(), Some("1:3"));
    }

    #[test]
    fn an_offset_outside_the_text_or_inside_a_character_has_no_position() {
        assert_eq!(text("one", 4), None);
        assert_eq!(text("\u{e9}", 1), None);
    }
}
