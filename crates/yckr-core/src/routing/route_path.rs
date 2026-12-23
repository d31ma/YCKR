pub struct RoutePath;

impl RoutePath {
    const MAX_PATH_BYTES: usize = 1_024;
    const REST_MARK: &'static str = "...";

    pub fn pattern(base: &str, path: &str) -> Result<String, String> {
        Self::check_start(base)?;
        Self::check_start(path)?;
        let joined = Self::joined(base, path);
        Self::check_length(&joined)?;
        Self::pattern_of(&joined)
    }

    fn joined(base: &str, path: &str) -> String {
        if [base == "/", path.is_empty()] == [true, false] {
            return path.to_owned();
        }
        format!("{base}{path}")
    }

    pub fn template(pattern: &str) -> String {
        let segments: Vec<String> = pattern.split('/').map(Self::template_segment).collect();
        segments.join("/")
    }

    pub fn parameter_names(pattern: &str) -> Vec<String> {
        pattern
            .split('/')
            .filter_map(|segment| segment.strip_prefix('_'))
            .map(|name| String::from(Self::without_rest_mark(name)))
            .collect()
    }

    pub fn has_parameter(pattern: &str, name: &str) -> bool {
        Self::parameter_names(pattern)
            .iter()
            .any(|parameter| parameter == name)
    }

    pub(super) fn rest_parameter(pattern: &str) -> Option<(&str, &str)> {
        let (before, last) = pattern.rsplit_once('/')?;
        let name = last.strip_prefix('_')?.strip_suffix(Self::REST_MARK)?;
        Some((before, name))
    }

    pub fn valid_parameter_name(value: &str) -> bool {
        let checks = [
            (1..=64).contains(&value.len()),
            Self::starts_with_lowercase(value),
            value.bytes().all(Self::parameter_byte),
        ];
        checks.iter().all(|passed| *passed)
    }

    pub fn valid_static_segment(segment: &str) -> bool {
        let checks = [
            !segment.is_empty(),
            !segment.starts_with('-'),
            !segment.ends_with('-'),
            !segment.contains("--"),
            segment.bytes().all(Self::static_byte),
        ];
        checks.iter().all(|passed| *passed)
    }

    fn without_rest_mark(name: &str) -> &str {
        name.strip_suffix(Self::REST_MARK).unwrap_or(name)
    }

    fn template_segment(segment: &str) -> String {
        match segment.strip_prefix('_') {
            Some(name) => format!("{{{name}}}"),
            None => segment.to_owned(),
        }
    }

    fn starts_with_lowercase(value: &str) -> bool {
        value
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
    }

    fn parameter_byte(byte: u8) -> bool {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'
    }

    fn static_byte(byte: u8) -> bool {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
    }

    fn check_start(path: &str) -> Result<(), String> {
        if path.is_empty() || path.starts_with('/') {
            return Ok(());
        }
        Err(format!(
            "The route path '{path}' must start with '/', for example \"/orders\"."
        ))
    }

    fn check_length(joined: &str) -> Result<(), String> {
        if joined.len() > Self::MAX_PATH_BYTES {
            return Err(String::from("A route path may be at most 1024 bytes long."));
        }
        Ok(())
    }

    fn pattern_of(joined: &str) -> Result<String, String> {
        if joined.is_empty() || joined == "/" {
            return Ok(String::from("/"));
        }
        Self::internal_pattern(joined)
    }

    fn internal_pattern(joined: &str) -> Result<String, String> {
        Self::check_rest_is_last(joined)?;
        let mut names = Vec::new();
        let segments = joined[1..]
            .split('/')
            .map(|segment| Self::internal_segment(segment, joined, &mut names))
            .collect::<Result<Vec<String>, String>>()?;
        Ok(format!("/{}", segments.join("/")))
    }

    fn check_rest_is_last(joined: &str) -> Result<(), String> {
        let earlier = joined
            .rsplit('/')
            .skip(1)
            .find(|segment| Self::is_rest_part(segment));
        earlier.map_or(Ok(()), |segment| {
            Err(format!(
                "The path variable '{segment}' takes the rest of the path, so it must be the last part of '{joined}'."
            ))
        })
    }

    fn is_rest_part(segment: &str) -> bool {
        Self::braced_name(segment).is_some_and(|name| name.ends_with(Self::REST_MARK))
    }

    fn internal_segment(
        segment: &str,
        path: &str,
        names: &mut Vec<String>,
    ) -> Result<String, String> {
        Self::check_part_not_empty(segment, path)?;
        Self::braced_name(segment).map_or_else(
            || Self::static_part(segment, path),
            |name| Self::parameter_part(name, segment, path, names),
        )
    }

    fn check_part_not_empty(segment: &str, path: &str) -> Result<(), String> {
        if segment.is_empty() {
            return Err(format!(
                "The route path '{path}' has an empty part. Remove the extra '/'."
            ));
        }
        Ok(())
    }

    fn braced_name(segment: &str) -> Option<&str> {
        segment
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
    }

    fn static_part(segment: &str, path: &str) -> Result<String, String> {
        if Self::valid_static_segment(segment) {
            return Ok(segment.to_owned());
        }
        Err(format!(
            "The part '{segment}' of the route path '{path}' may use only lowercase letters, digits and single hyphens. A path variable is written in braces, like {{id}}."
        ))
    }

    fn parameter_part(
        name: &str,
        segment: &str,
        path: &str,
        names: &mut Vec<String>,
    ) -> Result<String, String> {
        let plain_name = Self::without_rest_mark(name);
        Self::check_parameter_name(plain_name, segment, path)?;
        Self::check_unique_name(plain_name, path, names)?;
        names.push(plain_name.to_owned());
        Ok(format!("_{name}"))
    }

    fn check_parameter_name(name: &str, segment: &str, path: &str) -> Result<(), String> {
        if !Self::valid_parameter_name(name) {
            return Err(format!(
                "The path variable '{segment}' in '{path}' needs a name of lowercase letters, digits and underscores, for example {{id}}."
            ));
        }
        Ok(())
    }

    fn check_unique_name(name: &str, path: &str, names: &[String]) -> Result<(), String> {
        if names.iter().any(|earlier| earlier == name) {
            return Err(format!(
                "The path variable '{{{name}}}' appears twice in '{path}'. Give each path variable its own name."
            ));
        }
        Ok(())
    }
}
