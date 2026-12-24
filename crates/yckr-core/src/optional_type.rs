pub struct OptionalType;

impl OptionalType {
    const EMPTY: [&'static str; 4] = ["null", "undefined", "None", "nil"];
    const SEPARATORS: [char; 2] = ['|', ','];
    const UNION_LANGUAGES: [&'static str; 5] = ["ts", "js", "py", "php", "rb"];
    const GO: &'static str = "go";
    const GO_ERROR: &'static str = "error";
    const RUST: &'static str = "rs";
    const RUST_RESULTS: [&'static str; 2] = ["Result<", "std::result::Result<"];
    const WRAPPERS: [(&'static str, &'static str, &'static str); 13] = [
        ("go", "*", ""),
        ("py", "Optional[", "]"),
        ("py", "typing.Optional[", "]"),
        ("php", "?", ""),
        ("js", "?", ""),
        ("kt", "", "?"),
        ("cs", "", "?"),
        ("dart", "", "?"),
        ("rb", "", "?"),
        ("rs", "Option<", ">"),
        ("fs", "", " option"),
        ("fs", "Option<", ">"),
        ("hpp", "std::optional<", ">"),
    ];

    #[must_use]
    pub fn value(language: &str, written: &str) -> String {
        let answered = Self::without_error(language, written.trim());
        let named = Self::without_empty_word(language, answered);
        Self::without_wrapper(language, named).trim().to_owned()
    }

    #[must_use]
    pub fn is_go(language: &str) -> bool {
        language == Self::GO
    }

    #[must_use]
    pub fn is_rust(language: &str) -> bool {
        language == Self::RUST
    }

    #[must_use]
    pub fn without_go_error<'a>(language: &str, written: &'a str) -> &'a str {
        let pair = written
            .strip_prefix('(')
            .and_then(|rest| rest.strip_suffix(')'))
            .and_then(|rest| rest.split_once(','));
        let answered = pair
            .filter(|(_, second)| [language, second.trim()] == [Self::GO, Self::GO_ERROR])
            .map(|(first, _)| first.trim());
        answered.unwrap_or(written)
    }

    #[must_use]
    pub fn without_error<'a>(language: &str, written: &'a str) -> &'a str {
        let answered = Self::without_rust_error(language, written);
        Self::without_go_error(language, answered)
    }

    fn without_rust_error<'a>(language: &str, written: &'a str) -> &'a str {
        Self::RUST_RESULTS
            .iter()
            .filter(|_| Self::is_rust(language))
            .find_map(|before| written.strip_prefix(before)?.strip_suffix('>'))
            .and_then(Self::rust_model)
            .unwrap_or(written)
    }

    fn rust_model(pair: &str) -> Option<&str> {
        let (model, error) = pair.split_at_checked(Self::first_comma(pair)?)?;
        let named = !error.replace(',', "").trim().is_empty();
        named.then(|| model.trim())
    }

    fn first_comma(pair: &str) -> Option<usize> {
        let mut depth = 0_i32;
        pair.bytes().position(|byte| {
            depth += Self::nesting_change(byte);
            [byte == b',', depth == 0] == [true, true]
        })
    }

    fn nesting_change(byte: u8) -> i32 {
        match byte {
            b'(' | b'[' | b'<' => 1,
            b')' | b']' | b'>' => -1,
            _ => 0,
        }
    }

    fn without_empty_word<'a>(language: &str, written: &'a str) -> &'a str {
        let kept: Vec<&str> = written
            .split(Self::SEPARATORS)
            .map(str::trim)
            .filter(|word| !Self::EMPTY.contains(word))
            .collect();
        let single = [Self::UNION_LANGUAGES.contains(&language), kept.len() == 1] == [true, true];
        kept.first().copied().filter(|_| single).unwrap_or(written)
    }

    fn without_wrapper<'a>(language: &str, written: &'a str) -> &'a str {
        Self::WRAPPERS
            .iter()
            .filter(|(wrapped, _, _)| *wrapped == language)
            .find_map(|(_, before, after)| written.strip_prefix(before)?.strip_suffix(after))
            .unwrap_or(written)
    }
}

#[cfg(test)]
mod tests {
    use super::OptionalType;

    #[test]
    fn a_type_that_may_be_empty_names_its_value_in_every_language() {
        let cases = [
            ("go", "*Mirror"),
            ("go", "(Mirror, error)"),
            ("go", "(*Mirror, error)"),
            ("ts", "Mirror | null"),
            ("ts", "undefined | Mirror"),
            ("js", "Mirror|null"),
            ("js", "?Mirror"),
            ("py", "Mirror | None"),
            ("py", "Optional[Mirror]"),
            ("py", "typing.Optional[Mirror]"),
            ("php", "?Mirror"),
            ("php", "Mirror|null"),
            ("java", "Mirror"),
            ("kt", "Mirror?"),
            ("cs", "Mirror?"),
            ("dart", "Mirror?"),
            ("rs", "Option<Mirror>"),
            ("rs", "Result<Mirror, DiskFull>"),
            ("rs", "Result<Option<Mirror>, DiskFull>"),
            ("rs", "std::result::Result<Option<Mirror>, DiskFull>"),
            ("fs", "Mirror option"),
            ("rb", "Mirror, nil"),
            ("rb", "Mirror?"),
            ("hpp", "std::optional<Mirror>"),
        ];
        for (language, written) in cases {
            assert_eq!(
                OptionalType::value(language, written),
                "Mirror",
                "{language}: {written}"
            );
        }
    }

    #[test]
    fn only_the_go_error_is_taken_off() {
        let cases = [
            ("go", "(Mirror, error)", "Mirror"),
            ("go", "( Mirror ,error )", "Mirror"),
            ("go", "(*Mirror, error)", "*Mirror"),
            ("go", "(Mirror, string)", "(Mirror, string)"),
            ("go", "(Mirror, int, error)", "(Mirror, int, error)"),
            ("ts", "(Mirror, error)", "(Mirror, error)"),
        ];
        for (language, written, expected) in cases {
            assert_eq!(
                OptionalType::without_go_error(language, written),
                expected,
                "{language}: {written}"
            );
        }
    }

    #[test]
    fn the_error_is_taken_off_in_go_and_rust_only() {
        let cases = [
            ("go", "(Mirror, error)", "Mirror"),
            ("rs", "Mirror", "Mirror"),
            ("rs", "Result<Mirror, DiskFull>", "Mirror"),
            ("rs", "std::result::Result<Mirror, DiskFull>", "Mirror"),
            ("rs", "Result<\n    Mirror,\n    DiskFull,\n>", "Mirror"),
            ("rs", "Result<Mirror, Box<dyn Error + Send>>", "Mirror"),
            ("rs", "Result<Mirror, Pair<First, Second>>", "Mirror"),
            ("rs", "Result<Option<Mirror>, DiskFull>", "Option<Mirror>"),
            ("rs", "Result<Pair<A, B>, DiskFull>", "Pair<A, B>"),
            ("rs", "Result<Mirror>", "Result<Mirror>"),
            ("rs", "Result<Mirror,>", "Result<Mirror,>"),
            ("rs", "(Mirror, error)", "(Mirror, error)"),
            ("go", "Result<Mirror, DiskFull>", "Result<Mirror, DiskFull>"),
            ("ts", "Result<Mirror, DiskFull>", "Result<Mirror, DiskFull>"),
            (
                "hpp",
                "Result<Mirror, DiskFull>",
                "Result<Mirror, DiskFull>",
            ),
        ];
        for (language, written, expected) in cases {
            assert_eq!(
                OptionalType::without_error(language, written),
                expected,
                "{language}: {written}"
            );
        }
    }

    #[test]
    fn another_type_keeps_its_text() {
        let cases = [
            ("go", "(Mirror, string)"),
            ("go", "[]Mirror"),
            ("java", "Option<Mirror>"),
            ("ts", "Mirror | Order"),
            ("ts", "Promise<Mirror>"),
            ("rs", "Result<Mirror>"),
            ("rs", "Vec<Mirror>"),
            ("ts", "Result<Mirror, Error>"),
            ("cs", "Task<Mirror>"),
            ("ts", "null"),
        ];
        for (language, written) in cases {
            assert_eq!(
                OptionalType::value(language, written),
                written,
                "{language}"
            );
        }
    }
}
