use super::routes::ReturnType;
use super::{Input, matching, words};
use crate::own_line_marker::OwnLineMarker;
use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;
use yckr_core::groovy_source::GroovySource;
use yckr_core::php_doc::PhpDoc;
use yckr_core::route_types::RouteTypes;
use yckr_core::yard::Yard;

pub struct WorkerReturns;

impl WorkerReturns {
    const METHOD: &'static str = "POST";
    const RETURNS_TAG: &'static str = "@returns";
    const MARKER_STARTS: [&'static str; 3] = ["@", "[", "#["];
    const BODY: [char; 3] = ['{', '}', ';'];
    const METHOD_WORDS: [&'static str; 6] = ["def", "fn", "func", "fun", "function", "member"];

    pub fn read(path: &Path, source: &str, after: usize) -> Option<String> {
        let written = path.extension()?.to_str()?;
        let mask = yckr_core::lexical::code_mask(written, source);
        let input = Input {
            path,
            source,
            code: OwnLineMarker::visible_code(source, &mask.code),
            extension: GroovySource::syntax(written),
            manual_helpers: BTreeSet::new(),
            job: false,
        };
        let start = Self::declaration_start(&input.code, after);
        let name = Self::name_at(&input.code, start)?;
        let list = Self::parameter_list(&input, name.end)?;
        Self::stands_directly(&input.code[start..name.start])
            .then(|| Self::returned(&input, start, &list))
    }

    fn declaration_start(code: &str, after: usize) -> usize {
        let mut offset = after;
        for line in code[after..].split_inclusive('\n') {
            let text = line.trim_start();
            if !Self::is_passed_over(text) {
                return offset + line.len() - text.len();
            }
            offset += line.len();
        }
        code.len()
    }

    fn is_passed_over(text: &str) -> bool {
        let marker = Self::MARKER_STARTS
            .iter()
            .any(|start| text.starts_with(start));
        [marker, text.is_empty()].contains(&true)
    }

    fn name_at(code: &str, start: usize) -> Option<Range<usize>> {
        code[start..]
            .match_indices(Self::METHOD)
            .map(|(at, name)| start + at..start + at + name.len())
            .find(|name| Self::stands_alone(code, name))
    }

    fn stands_alone(code: &str, name: &Range<usize>) -> bool {
        let before = code[..name.start].chars().next_back();
        let after = code[name.end..].chars().next();
        ![before, after].into_iter().flatten().any(Self::joins_word)
    }

    fn joins_word(character: char) -> bool {
        [character.is_ascii_alphanumeric(), character == '_'].contains(&true)
    }

    fn stands_directly(before_name: &str) -> bool {
        let methods = words(before_name)
            .filter(|word| Self::METHOD_WORDS.contains(word))
            .count();
        [methods <= 1, !before_name.contains(Self::BODY)] == [true, true]
    }

    fn parameter_list(input: &Input<'_>, name_end: usize) -> Option<Range<usize>> {
        let rest = &input.code[name_end..];
        let opening = name_end + rest.len() - rest.trim_start().len();
        let closing = input.code[opening..]
            .starts_with('(')
            .then(|| matching(&input.code, opening, b'(', b')'))
            .flatten();
        let bare = (input.extension == "rb").then_some(name_end..name_end);
        closing.map(|closing| opening..closing + 1).or(bare)
    }

    fn returned(input: &Input<'_>, start: usize, list: &Range<usize>) -> String {
        let written = ReturnType::read(input, start, list.start, list.end, Self::METHOD);
        if written.is_empty() {
            return Self::documented(input, start);
        }
        written
    }

    fn documented(input: &Input<'_>, start: usize) -> String {
        let comment = Self::comment_before(&input.source[..start]);
        match input.extension {
            "rb" => Yard::return_type(&Yard::comments_before(input.source, start)),
            "js" => RouteTypes::documented_type(comment, Self::RETURNS_TAG, ""),
            "php" => PhpDoc::return_type(comment).unwrap_or_default(),
            _ => String::new(),
        }
    }

    fn comment_before(source: &str) -> &str {
        let mut rest = source.trim_end();
        while let Some(shorter) = Self::without_marker_line(rest) {
            rest = shorter;
        }
        rest.strip_suffix("*/")
            .and_then(|body| body.rfind("/**").map(|open| &body[open + 3..]))
            .unwrap_or_default()
    }

    fn without_marker_line(source: &str) -> Option<&str> {
        let (before, line) = source.rsplit_once('\n')?;
        let text = line.trim_start();
        let marker = Self::MARKER_STARTS
            .iter()
            .any(|start| text.starts_with(start));
        marker.then(|| before.trim_end())
    }
}
