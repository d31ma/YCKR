use std::ops::Range;

pub(super) struct GoConstants<'c> {
    code: &'c str,
}

impl<'c> GoConstants<'c> {
    const EXTENSION: &'static str = "go";
    const CONSTANT: &'static str = "const";
    const GROUP_START: &'static str = "(";
    const GROUP_END: char = ')';
    const FUNCTION: &'static str = "func";
    const VARIABLE: &'static str = "var";
    const NEW_NAME: &'static str = ":=";

    pub(super) const fn new(code: &'c str) -> Self {
        Self { code }
    }

    pub(super) fn holds(&self, extension: &str, argument: &Range<usize>) -> bool {
        let name = self.code.get(argument.clone()).unwrap_or("").trim();
        [
            extension == Self::EXTENSION,
            Self::is_name(name),
            self.declares(Self::CONSTANT, name),
            !self.is_also_a_variable(name),
        ] == [true; 4]
    }

    fn is_name(name: &str) -> bool {
        !name.is_empty() && name.chars().all(Self::name_character)
    }

    fn declares(&self, keyword: &str, name: &str) -> bool {
        self.declaration_lines(keyword)
            .iter()
            .any(|line| Self::declared_names(line).any(|declared| declared == name))
    }

    fn declaration_lines(&self, keyword: &str) -> Vec<&'c str> {
        let mut grouped = false;
        self.code
            .lines()
            .filter_map(|line| Self::declaration_line(line.trim(), keyword, &mut grouped))
            .collect()
    }

    fn declaration_line(line: &'c str, keyword: &str, grouped: &mut bool) -> Option<&'c str> {
        let single = Self::after_keyword(line, keyword);
        let opens = single.is_some_and(|rest| rest.starts_with(Self::GROUP_START));
        let declared = single.or_else(|| grouped.then_some(line));
        *grouped = opens || (*grouped && !line.starts_with(Self::GROUP_END));
        declared.filter(|_| !opens)
    }

    fn after_keyword<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
        line.strip_prefix(keyword)
            .filter(|rest| !rest.starts_with(Self::name_character))
            .map(str::trim_start)
    }

    fn declared_names(line: &str) -> impl Iterator<Item = &str> {
        line.split('=')
            .next()
            .unwrap_or("")
            .split(',')
            .filter_map(|part| part.split_whitespace().next())
    }

    fn is_also_a_variable(&self, name: &str) -> bool {
        [
            self.code
                .lines()
                .any(|line| Self::assigns_new_name(line, name)),
            self.declares(Self::VARIABLE, name),
            self.is_a_parameter(name),
        ]
        .contains(&true)
    }

    fn assigns_new_name(line: &str, name: &str) -> bool {
        line.match_indices(Self::NEW_NAME)
            .any(|(at, _)| Self::has_word(&line[..at], name))
    }

    fn is_a_parameter(&self, name: &str) -> bool {
        self.code
            .match_indices(Self::FUNCTION)
            .filter_map(|(at, _)| self.code[at..].split('{').next())
            .any(|signature| Self::has_word(signature, name))
    }

    fn has_word(text: &str, name: &str) -> bool {
        text.split(|character| !Self::name_character(character))
            .any(|word| word == name)
    }

    fn name_character(character: char) -> bool {
        character.is_alphanumeric() || character == '_'
    }
}
