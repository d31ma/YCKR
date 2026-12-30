use crate::source_word::SourceWord;
use std::ops::Range;

pub struct SourceWords<'a> {
    source: &'a str,
    code: Vec<bool>,
    lines: Vec<Range<usize>>,
    words: Vec<SourceWord>,
}

impl<'a> SourceWords<'a> {
    const ANNOTATION_STARTS: [u8; 3] = *b"@#[";

    #[must_use]
    pub fn read(extension: &str, source: &'a str) -> Self {
        let code = crate::lexical::code_mask(extension, source).code;
        let lines = Self::lines(source);
        let words = lines
            .iter()
            .enumerate()
            .flat_map(|(line, range)| Self::words_in(source, &code, line, range.clone()))
            .collect();
        Self {
            source,
            code,
            lines,
            words,
        }
    }

    #[must_use]
    pub fn words(&self) -> &[SourceWord] {
        &self.words
    }

    #[must_use]
    pub fn text(&self, word: SourceWord) -> &str {
        &self.source[word.range()]
    }

    #[must_use]
    pub fn between(&self, first: SourceWord, second: SourceWord) -> &str {
        &self.source[first.end..second.start]
    }

    #[must_use]
    pub fn byte_before(&self, word: SourceWord) -> Option<u8> {
        self.source.as_bytes()[..word.start].last().copied()
    }

    #[must_use]
    pub fn is_called(&self, word: SourceWord) -> bool {
        self.source[word.end..].trim_start().starts_with('(')
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    #[must_use]
    pub fn signature_lines(&self, name: SourceWord) -> Range<usize> {
        let end = self
            .parameters_end(name)
            .map_or(name.line, |at| self.line_of(at));
        name.line..end + 1
    }

    #[must_use]
    pub fn comment_lines_above(&self, line: usize) -> Range<usize> {
        let count = (0..line)
            .rev()
            .take_while(|&above| self.is_note(above))
            .count();
        line - count..line
    }

    fn parameters_end(&self, name: SourceWord) -> Option<usize> {
        let line_end = self.lines[name.line].end;
        let open = (name.end..line_end).find(|&at| self.is_code_byte(at, b'('))?;
        (open..self.source.len())
            .scan(0_usize, |depth, at| {
                *depth += usize::from(self.is_code_byte(at, b'('));
                *depth -= usize::from(self.is_code_byte(at, b')'));
                Some((at, *depth))
            })
            .find(|&(_, depth)| depth == 0)
            .map(|(at, _)| at)
    }

    fn line_of(&self, at: usize) -> usize {
        self.lines.partition_point(|line| line.end <= at)
    }

    fn is_code_byte(&self, at: usize, byte: u8) -> bool {
        self.code[at] && self.source.as_bytes()[at] == byte
    }

    fn is_note(&self, line: usize) -> bool {
        let range = self.lines[line].clone();
        let blank = self.source[range.clone()].trim().is_empty();
        let first_code = range
            .filter(|&at| self.code[at])
            .map(|at| self.source.as_bytes()[at])
            .find(|byte| !byte.is_ascii_whitespace());
        !blank && first_code.is_none_or(|byte| Self::ANNOTATION_STARTS.contains(&byte))
    }

    fn lines(source: &str) -> Vec<Range<usize>> {
        source
            .split_inclusive('\n')
            .scan(0, |end, line| {
                let start = *end;
                *end += line.len();
                Some(start..*end)
            })
            .collect()
    }

    fn words_in(source: &str, code: &[bool], line: usize, range: Range<usize>) -> Vec<SourceWord> {
        let places: Vec<usize> = range
            .filter(|&at| SourceWord::is_word_byte(source.as_bytes()[at]))
            .collect();
        places
            .chunk_by(|first, second| first + 1 == *second)
            .map(|run| SourceWord {
                start: run[0],
                end: run[0] + run.len(),
                line,
                code: code[run[0]],
            })
            .collect()
    }
}
