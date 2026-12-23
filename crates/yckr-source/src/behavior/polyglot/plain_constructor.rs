use super::{Input, Type};

pub(super) struct PlainConstructor<'a> {
    input: &'a Input<'a>,
    language: &'a str,
}

impl<'a> PlainConstructor<'a> {
    const CLOSED_WORDS: [&'static str; 4] = ["abstract", "sealed", "interface", "mixin"];
    const HIDDEN_WORDS: [&'static str; 3] = ["private", "fileprivate", "protected"];
    const FAILING_WORDS: [&'static str; 2] = ["throws", "async"];
    const OPEN_WHEN_SEALED: [&'static str; 2] = ["cs", "java"];
    const STRUCTURE: &'static str = "struct";
    const RUST_RESULT: &'static str = "Self";

    pub(super) fn new(input: &'a Input<'a>, language: &'a str) -> Self {
        Self { input, language }
    }

    pub(super) fn service(&self, declared: Type) -> Option<Type> {
        if declared.constructor.is_some() {
            return Some(declared);
        }
        match self.language {
            "go" => Some(declared).filter(|known| self.is_structure(known)),
            "rs" => self.rust_service(declared),
            _ => self.class(declared),
        }
    }

    fn is_structure(&self, declared: &Type) -> bool {
        self.header(declared)
            .split(|letter: char| !letter.is_alphanumeric())
            .any(|word| word == Self::STRUCTURE)
    }

    fn class(&self, declared: Type) -> Option<Type> {
        let plain = [
            !self.is_closed(&declared),
            self.opens_empty(&declared),
            self.every_constructor_is_empty(&declared),
            self.sets_every_field(&declared),
        ] == [true; 4];
        plain.then_some(declared)
    }

    fn is_closed(&self, declared: &Type) -> bool {
        let sealed_opens = Self::OPEN_WHEN_SEALED.contains(&self.language);
        self.header(declared)
            .split_whitespace()
            .filter(|word| [*word == "sealed", sealed_opens] != [true, true])
            .any(|word| Self::CLOSED_WORDS.contains(&word))
    }

    fn header(&self, declared: &Type) -> &str {
        &self.input.code[declared.declaration..declared.body.start]
    }

    fn after_name(&self, declared: &Type) -> &str {
        self.input.code[declared.keyword.end..declared.body.start]
            .split_once(declared.name.as_str())
            .map_or("", |(_, rest)| rest.trim())
    }

    fn opens_empty(&self, declared: &Type) -> bool {
        let rest = self.after_name(declared);
        let takes_values = rest.starts_with('(') && !Self::is_empty_call(rest);
        [
            takes_values,
            rest.starts_with('<'),
            rest.contains("constructor"),
        ] == [false; 3]
    }

    fn is_empty_call(rest: &str) -> bool {
        Self::after_empty_call(rest).is_some_and(|after| {
            !Self::FAILING_WORDS
                .iter()
                .any(|word| after.starts_with(word))
        })
    }

    fn after_empty_call(rest: &str) -> Option<&str> {
        rest.trim_start()
            .strip_prefix('(')?
            .trim_start()
            .strip_prefix(')')
            .map(str::trim_start)
    }

    fn constructor_word<'t>(&self, declared: &'t Type) -> &'t str {
        match self.language {
            "kt" => "constructor",
            "swift" => "init",
            _ => &declared.name,
        }
    }

    fn every_constructor_is_empty(&self, declared: &Type) -> bool {
        let body = &self.input.code[declared.body.clone()];
        let word = self.constructor_word(declared);
        let tokens = super::tokens(body);
        tokens
            .iter()
            .enumerate()
            .filter(|(_, (_, found))| *found == word)
            .all(|(index, (at, _))| {
                let before = index.checked_sub(1).map_or("", |last| tokens[last].1);
                self.is_plain_use(before, body[at + word.len()..].trim_start())
            })
    }

    fn is_plain_use(&self, before: &str, rest: &str) -> bool {
        match rest.chars().next() {
            Some('(') => Self::is_empty_call(rest) && !Self::HIDDEN_WORDS.contains(&before),
            Some('.') => self.language != "dart",
            Some('?' | '!') => self.language != "swift",
            _ => true,
        }
    }

    fn sets_every_field(&self, declared: &Type) -> bool {
        let body = &self.input.code[declared.body.clone()];
        match self.language {
            "cs" => !super::tokens(body)
                .iter()
                .any(|(_, word)| *word == "required"),
            "swift" => body.contains("init(") || Self::fields_have_values(declared),
            _ => true,
        }
    }

    fn fields_have_values(declared: &Type) -> bool {
        declared
            .fields
            .iter()
            .filter(|field| !field.is_static)
            .all(|field| !field.uninitialized || field.type_source.trim().ends_with('?'))
    }

    fn rust_service(&self, declared: Type) -> Option<Type> {
        if super::has_rust_new_function(self.input, &declared) {
            return self.rust_new(declared);
        }
        let empty = [
            self.after_name(&declared)
                .trim_end_matches(['{', ';'])
                .trim()
                .is_empty(),
            self.input.code[declared.body.clone()].trim().is_empty(),
        ];
        (empty == [true, true]).then_some(declared)
    }

    fn rust_new(&self, declared: Type) -> Option<Type> {
        let body = super::rust_impl_body(self.input, &declared.name)?;
        let (_, rest) = self.input.code[body].split_once("fn new")?;
        let result = Self::after_empty_call(rest)?
            .strip_prefix("->")?
            .split(['{', '\n'])
            .next()?
            .trim();
        [Self::RUST_RESULT, declared.name.as_str()]
            .contains(&result)
            .then_some(Type {
                constructor: Some(Vec::new()),
                ..declared
            })
    }
}
