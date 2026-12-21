use std::ops::Range;

pub struct OwnLineMarker;

impl OwnLineMarker {
    pub fn find(
        relative: &str,
        source: &str,
        names: &[&str],
    ) -> Result<Vec<Range<usize>>, &'static str> {
        let language = relative.rsplit_once('.').map_or("", |(_, value)| value);
        let mask = yckr_core::lexical::code_mask(language, source);
        Self::refuse_unreadable(mask.error)?;
        let code = Self::visible_code(source, &mask.code);
        let prefix = Self::annotation_prefix(language);
        Ok(Self::marker_lines(&code, prefix, names))
    }

    fn refuse_unreadable(error: Option<&'static str>) -> Result<(), &'static str> {
        error.map_or(Ok(()), Err)
    }

    fn marker_lines(code: &str, prefix: &str, names: &[&str]) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        let mut offset = 0;
        for line in code.split_inclusive('\n') {
            let at = offset + line.len() - line.trim_start().len();
            offset += line.len();
            if Self::is_marker(line, prefix, names) {
                found.push(at..offset);
            }
        }
        found
    }

    pub fn visible_code(source: &str, visible: &[bool]) -> String {
        let mut code = String::new();
        for (byte, is_visible) in source.bytes().zip(visible) {
            let kept = *is_visible || matches!(byte, b'\n' | b'\r');
            code.push(if kept { char::from(byte) } else { ' ' });
        }
        code
    }

    fn annotation_prefix(language: &str) -> &'static str {
        match language {
            "rs" | "php" | "rb" => "#[",
            "cs" => "[",
            "fs" => "[<",
            _ => "@",
        }
    }

    fn is_marker(line: &str, prefix: &str, names: &[&str]) -> bool {
        let Some(rest) = line.trim().strip_prefix(prefix) else {
            return false;
        };
        let name = rest
            .split(|character: char| !character.is_ascii_alphanumeric() && character != '_')
            .next()
            .unwrap_or_default();
        names.contains(&name)
    }
}
