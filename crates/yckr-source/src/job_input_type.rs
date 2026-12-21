pub struct JobInputType;

impl JobInputType {
    const DOCUMENTED: [&'static str; 2] = ["@param {", "---@param "];

    pub fn read(language: &str, source: &str, written: &str) -> Option<String> {
        let named = Self::named(written);
        let typed = Self::written_type(language, written);
        typed.or_else(|| Self::documented(source, &named))
    }

    fn named(written: &str) -> String {
        written
            .rsplit(|character: char| !character.is_ascii_alphanumeric() && character != '_')
            .find(|word| !word.is_empty())
            .unwrap_or_default()
            .to_owned()
    }

    fn written_type(language: &str, written: &str) -> Option<String> {
        written.split_once(':').map_or_else(
            || Self::type_by_words(language, written),
            |(_, after)| Some(after.trim().to_owned()),
        )
    }

    fn type_by_words(language: &str, written: &str) -> Option<String> {
        let words: Vec<&str> = written.split_whitespace().collect();
        let kept = match language {
            "go" => words.get(1..).unwrap_or_default().to_vec(),
            "php" => Self::without_variables(&words),
            _ => words[..words.len().saturating_sub(1)].to_vec(),
        };
        Some(kept.join(" ")).filter(|value| !value.is_empty())
    }

    fn without_variables<'a>(words: &[&'a str]) -> Vec<&'a str> {
        words
            .iter()
            .copied()
            .filter(|word| !word.starts_with('$'))
            .collect()
    }

    fn documented(source: &str, named: &str) -> Option<String> {
        source
            .lines()
            .find_map(|line| Self::documented_on(line, named))
    }

    fn documented_on(line: &str, named: &str) -> Option<String> {
        let rest = Self::DOCUMENTED
            .iter()
            .find_map(|prefix| line.split_once(prefix).map(|(_, rest)| rest))?;
        let words: Vec<&str> = rest
            .split(|character: char| character == '}' || character.is_whitespace())
            .filter(|word| !word.is_empty())
            .collect();
        Self::documented_pair(&words, named)
    }

    fn documented_pair(words: &[&str], named: &str) -> Option<String> {
        let position = words.iter().position(|word| *word == named)?;
        let other = usize::from(position == 0);
        words.get(other).map(|word| (*word).to_owned())
    }
}
