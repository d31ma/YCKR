use super::alias_models::AliasModels;
use crate::number_limit::NumberLimit;

pub struct AliasLimits;

impl AliasLimits {
    const JSDOC_TYPEDEF: &'static str = "@typedef";

    pub fn read(extension: &str, source: &str) -> Vec<(String, NumberLimit)> {
        source
            .lines()
            .filter_map(|line| Self::written(extension, line))
            .filter_map(|(name, text)| Self::limit(extension, name, text))
            .collect()
    }

    fn written<'a>(extension: &str, line: &'a str) -> Option<(&'a str, &'a str)> {
        match extension {
            "js" => Self::jsdoc(line),
            "go" => Self::go(line),
            "ts" => Self::assigned("type ", line),
            _ => AliasModels::keyword(extension).and_then(|keyword| Self::assigned(keyword, line)),
        }
    }

    fn jsdoc(line: &str) -> Option<(&str, &str)> {
        let (_, typedef) = line.split_once(Self::JSDOC_TYPEDEF)?;
        let (text, name) = typedef.trim().strip_prefix('{')?.split_once('}')?;
        Some((name.split_whitespace().next()?, text))
    }

    fn go(line: &str) -> Option<(&str, &str)> {
        let (name, text) = line
            .strip_prefix("type ")?
            .trim()
            .split_once(char::is_whitespace)?;
        Some((name, text.trim_start_matches('=')))
    }

    fn assigned<'a>(keyword: &str, line: &'a str) -> Option<(&'a str, &'a str)> {
        AliasModels::without_visibility(line)
            .strip_prefix(keyword)?
            .split_once('=')
    }

    fn limit(extension: &str, name: &str, text: &str) -> Option<(String, NumberLimit)> {
        let text = text.trim().trim_end_matches(';');
        NumberLimit::of(extension, text).map(|limit| (name.trim().to_owned(), limit))
    }
}
