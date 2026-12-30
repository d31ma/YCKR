use std::ops::Range;

pub struct JoinedText<'a> {
    joined: Vec<&'a str>,
    file: Vec<&'a str>,
}

impl<'a> JoinedText<'a> {
    #[must_use]
    pub fn new(joined: &'a str, file: &'a str) -> Self {
        Self {
            joined: joined.split_inclusive('\n').collect(),
            file: file.split_inclusive('\n').collect(),
        }
    }

    #[must_use]
    pub fn in_file(&self, span: Range<usize>) -> Option<Range<usize>> {
        if self.joined == self.file {
            return Some(span);
        }
        let (line, column) = self.line_and_column(span.start)?;
        let found = self.file_line(line).or_else(|| self.changed_line(line))?;
        let column = column.min(self.file[found].trim_end().len());
        let start = Self::start_of(&self.file, found) + column;
        let file_end = Self::start_of(&self.file, self.file.len());
        Some(start..(start + span.len()).min(file_end))
    }

    fn line_and_column(&self, at: usize) -> Option<(usize, usize)> {
        let mut end = 0;
        let line = self.joined.iter().position(|text| {
            end += text.len();
            at < end
        })?;
        let column = at + self.joined[line].len() - end;
        (column < self.joined[line].trim_end().len()).then_some((line, column))
    }

    fn file_line(&self, line: usize) -> Option<usize> {
        let runs: Vec<(usize, usize)> = (0..self.file.len())
            .filter(|&found| Self::same(self.joined[line], self.file[found]))
            .map(|found| (self.equal_lines(line, found), found))
            .collect();
        let longest = runs.iter().map(|&(length, _)| length).max()?;
        let mut best = runs.iter().filter(|&&(length, _)| length == longest);
        let &(_, found) = best.next()?;
        best.next().is_none().then_some(found)
    }

    fn changed_line(&self, line: usize) -> Option<usize> {
        let before = self.file_line(line.checked_sub(1)?)?;
        let after = self.file_line((line + 1).min(self.joined.len() - 1))?;
        (after == before + 2).then_some(before + 1)
    }

    fn equal_lines(&self, line: usize, found: usize) -> usize {
        let before = self.joined[..line]
            .iter()
            .rev()
            .zip(self.file[..found].iter().rev())
            .take_while(|(first, second)| Self::same(first, second));
        let after = self.joined[line..]
            .iter()
            .zip(&self.file[found..])
            .take_while(|(first, second)| Self::same(first, second));
        before.count() + after.count()
    }

    fn same(first: &str, second: &str) -> bool {
        first.trim_end() == second.trim_end()
    }

    fn start_of(lines: &[&str], line: usize) -> usize {
        lines[..line].iter().map(|text| text.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::JoinedText;

    const SERVICE: &str = "class Service {\n  first() {\n  }\n}\n";
    const ENTRY: &str = "class Entry {\n  first() {\n  }\n\n  wrong() {\n  }\n}\n";

    fn moved(joined: &str, marker: &str) -> Option<usize> {
        let at = joined.rfind(marker).unwrap_or(joined.len());
        JoinedText::new(joined, ENTRY)
            .in_file(at..at + 1)
            .map(|span| span.start)
    }

    #[test]
    fn a_place_after_a_joined_service_moves_back_to_the_file() {
        let joined = format!("{SERVICE}\n\n{ENTRY}");
        assert_eq!(moved(&joined, "wrong"), ENTRY.find("wrong"));
        assert_eq!(moved(&joined, "first"), ENTRY.find("first"));
    }

    #[test]
    fn a_place_in_a_file_that_was_not_joined_stays() {
        assert_eq!(moved(ENTRY, "wrong"), ENTRY.find("wrong"));
    }

    #[test]
    fn a_place_in_the_service_is_not_in_the_file() {
        let joined = format!("{SERVICE}{ENTRY}");
        assert_eq!(moved(&joined, "Service"), None);
        assert_eq!(moved(&joined, "outside"), None);
    }

    #[test]
    fn a_changed_line_is_found_between_its_neighbours() {
        let changed = ENTRY.replace("wrong()", "other(1)");
        let joined = format!("{SERVICE}{changed}");
        assert_eq!(moved(&joined, "other"), ENTRY.find("wrong"));
    }

    #[test]
    fn a_line_that_fits_two_places_equally_has_no_place() {
        let twice = "same\nother\nsame\n";
        let found = JoinedText::new("same\n", twice).in_file(0..1);
        assert_eq!(found, None);
    }
}
