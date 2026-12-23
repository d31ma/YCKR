use super::ruby_syntax::RubySyntax;
use super::test_clients::TestClients;
use super::{Input, Module, Type};
use serde_json::{Map, Value};
use std::path::Path;

pub(super) struct RubyNeeds<'a> {
    declared: &'a Type,
    all: bool,
    marked: bool,
    named: Option<String>,
    providers: Vec<(String, String)>,
}

impl<'a> RubyNeeds<'a> {
    const FIELD_WORDS: [&'static str; 3] = ["attr_reader ", "attr_accessor ", "attr_writer "];
    const NEEDS: [&'static str; 2] = ["#[Needs]", "#[Needs()]"];
    const NEEDS_ALL: &'static str = "#[NeedsAll";
    const NAMED: &'static str = "#[Named(\"";
    const QUOTE: char = '"';

    pub(super) fn table(module: &Module) -> Value {
        let mask = yckr_core::lexical::code_mask(&module.language, &module.source);
        let input = Input {
            path: Path::new(""),
            source: &module.source,
            code: super::visible_code(&module.source, mask.code),
        };
        let services: Vec<Type> = RubySyntax::declarations(&input, true)
            .unwrap_or_default()
            .into_iter()
            .filter(|declared| Self::is_service(module, &declared.name))
            .collect();
        services
            .iter()
            .map(|declared| Self::entry(&module.source, declared, &services))
            .collect::<Map<String, Value>>()
            .into()
    }

    fn is_service(module: &Module, name: &str) -> bool {
        let known = module.types.iter().find(|known| known.name == name);
        known.is_none_or(|known| {
            [
                known.configuration,
                super::super::testing::polyglot_unit(known).is_some(),
                TestClients::sends_requests(known),
            ] == [false; 3]
        })
    }

    fn entry(source: &str, declared: &Type, services: &[Type]) -> (String, Value) {
        let providers = RubyNeeds::providers(source, declared)
            .into_iter()
            .filter(|(_, provider)| services.iter().any(|service| service.name == *provider))
            .map(|(field, provider)| (field, Value::String(provider)))
            .collect::<Map<String, Value>>();
        (declared.name.clone(), providers.into())
    }

    fn providers(source: &str, declared: &'a Type) -> Vec<(String, String)> {
        let mut needs = Self {
            declared,
            all: Self::needs_all(&source[..declared.declaration]),
            marked: false,
            named: None,
            providers: Vec::new(),
        };
        source[declared.body.clone()]
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .for_each(|line| needs.read(line));
        needs.providers
    }

    fn needs_all(before: &str) -> bool {
        before
            .lines()
            .rev()
            .map(str::trim)
            .take_while(|line| line.starts_with('#'))
            .any(|line| line.starts_with(Self::NEEDS_ALL))
    }

    fn read(&mut self, line: &str) {
        if line.starts_with('#') {
            self.read_marker(line);
        } else {
            self.read_member(line);
        }
    }

    fn read_marker(&mut self, line: &str) {
        self.marked |= Self::NEEDS.contains(&line);
        let named = line
            .strip_prefix(Self::NAMED)
            .and_then(|rest| rest.split(Self::QUOTE).next());
        self.named = named.map(str::to_owned).or_else(|| self.named.take());
    }

    fn read_member(&mut self, line: &str) {
        let needed = [std::mem::take(&mut self.marked), self.all].contains(&true);
        let named = self.named.take();
        let fields = Self::FIELD_WORDS
            .iter()
            .find_map(|word| line.strip_prefix(word))
            .filter(|_| needed)
            .unwrap_or_default();
        let providers: Vec<(String, String)> = fields
            .split(',')
            .filter_map(|field| field.trim().strip_prefix(':'))
            .map(|field| (field.to_owned(), self.provider(field, named.as_deref())))
            .collect();
        self.providers.extend(providers);
    }

    fn provider(&self, field: &str, named: Option<&str>) -> String {
        let documented = self
            .declared
            .fields
            .iter()
            .find(|known| known.name == field)
            .map(|known| known.type_source.as_str())
            .filter(|kind| yckr_core::identifier::identifier(kind));
        named
            .or(documented)
            .map_or_else(|| Self::class_name(field), str::to_owned)
    }

    fn class_name(field: &str) -> String {
        field.split('_').map(Self::capitalized).collect()
    }

    fn capitalized(part: &str) -> String {
        let mut letters = part.chars();
        let first = letters.next().map(|first| first.to_ascii_uppercase());
        first.into_iter().chain(letters).collect()
    }
}
