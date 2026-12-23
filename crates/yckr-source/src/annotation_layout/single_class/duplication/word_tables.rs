use super::super::cohesion::Words;
use super::Tokens;
use std::ops::Range;

pub(super) struct WordTables;

impl WordTables {
    const OPENERS: [&'static str; 2] = ["{", "["];
    const PLAIN: [&'static str; 15] = [
        "{", "}", "[", "]", ",", ":", "=", ">", "-", "true", "false", "null", "True", "False",
        "None",
    ];

    pub(super) fn read(tokens: &Tokens<'_>, text: &str) -> Vec<Range<usize>> {
        let words = Words::read(tokens, text);
        (0..words.len())
            .filter(|at| Self::opens_value(&words, *at))
            .map(|open| words.inside(open))
            .filter(|inside| inside.clone().all(|at| Self::plain(&words, at)))
            .collect()
    }

    fn opens_value(words: &Words<'_>, at: usize) -> bool {
        Self::OPENERS.contains(&words.text(at)) & (words.text(at.wrapping_sub(1)) == "=")
    }

    fn plain(words: &Words<'_>, at: usize) -> bool {
        let written = words.text(at);
        let number = written.starts_with(|first: char| first.is_ascii_digit());
        let key = words.is_name(at) & (words.text(at + 1) == ":");
        words.is_literal(at) | number | key | Self::PLAIN.contains(&written)
    }
}
