mod mount_path;
mod percent_text;
mod rest_refusal;
mod rest_value;
mod route_candidate;
mod route_method;
mod route_path;

pub use mount_path::MountPath;
pub use rest_refusal::RestRefusal;
pub use route_method::RouteMethod;
pub use route_path::RoutePath;

#[cfg(test)]
mod mount_path_tests;
#[cfg(test)]
mod rest_route_tests;

use percent_text::PercentText;
use rest_value::RestValue;
use route_candidate::RouteCandidate;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RouteMatch {
    pub route: String,
    pub parameters: BTreeMap<String, String>,
}

impl RouteMatch {
    const MAX_SEGMENTS: usize = 64;
    const MAX_PARAMETER_BYTES: usize = 1_024;

    pub fn most_specific<'a>(
        routes: impl IntoIterator<Item = &'a str>,
        path: &str,
    ) -> Option<Self> {
        Self::find(routes, path).and_then(Result::ok)
    }

    pub fn find<'a>(
        routes: impl IntoIterator<Item = &'a str>,
        path: &str,
    ) -> Option<Result<Self, RestRefusal>> {
        let actual = Self::segments(path);
        routes
            .into_iter()
            .filter_map(|route| Self::candidate(route, path, actual.as_deref()))
            .min_by_key(RouteCandidate::order)
            .map(RouteCandidate::into_found)
    }

    fn candidate(route: &str, path: &str, actual: Option<&[&str]>) -> Option<RouteCandidate> {
        match RoutePath::rest_parameter(route) {
            Some((before, name)) => Self::rest_candidate(route, before, name, path),
            None => Self::fixed_candidate(route, actual?),
        }
    }

    fn fixed_candidate(route: &str, actual: &[&str]) -> Option<RouteCandidate> {
        let (parameters, matching_parts) = Self::bind(route, actual)?;
        let matched = Self {
            route: String::from(route),
            parameters,
        };
        Some(RouteCandidate::fixed(matching_parts, actual.len(), matched))
    }

    fn rest_candidate(route: &str, before: &str, name: &str, path: &str) -> Option<RouteCandidate> {
        let count = Self::segments(before)?.len();
        let (head, rest) = Self::split_rest(path, count)?;
        let (parameters, matching_parts) = Self::bind(before, &head)?;
        let found = Self::with_rest(route, name, rest, parameters);
        Some(RouteCandidate::rest(matching_parts, count, found))
    }

    fn split_rest(path: &str, count: usize) -> Option<(Vec<&str>, &str)> {
        let mut parts: Vec<&str> = path
            .trim_start_matches('/')
            .splitn(count + 1, '/')
            .collect();
        let rest = parts.pop().filter(|rest| !rest.is_empty())?;
        (parts.len() == count).then_some((parts, rest))
    }

    fn with_rest(
        route: &str,
        name: &str,
        rest: &str,
        mut parameters: BTreeMap<String, String>,
    ) -> Result<Self, RestRefusal> {
        let value = RestValue::read(rest).map_err(|reason| RestRefusal {
            route: String::from(route),
            parameter: String::from(name),
            reason,
        })?;
        parameters.insert(String::from(name), value);
        Ok(Self {
            route: String::from(route),
            parameters,
        })
    }

    fn segments(path: &str) -> Option<Vec<&str>> {
        let parts = Self::split_parts(path.trim_matches('/'));
        Self::usable_parts(parts)
    }

    fn split_parts(trimmed: &str) -> Vec<&str> {
        if trimmed.is_empty() {
            return Vec::new();
        }
        trimmed.split('/').collect()
    }

    fn usable_parts(parts: Vec<&str>) -> Option<Vec<&str>> {
        let usable = parts.len() <= Self::MAX_SEGMENTS && !parts.contains(&"");
        usable.then_some(parts)
    }

    fn bind(pattern: &str, path: &[&str]) -> Option<(BTreeMap<String, String>, u32)> {
        let pattern_segments = Self::segments(pattern)?;
        (pattern_segments.len() == path.len()).then_some(())?;
        let mut parameters = BTreeMap::new();
        let mut specificity = 0;
        pattern_segments
            .iter()
            .zip(path)
            .try_for_each(|(pattern_segment, actual)| {
                Self::bind_segment(pattern_segment, actual, &mut parameters, &mut specificity)
            })?;
        Some((parameters, specificity))
    }

    fn bind_segment(
        pattern_segment: &str,
        actual: &str,
        parameters: &mut BTreeMap<String, String>,
        specificity: &mut u32,
    ) -> Option<()> {
        pattern_segment.strip_prefix('_').map_or_else(
            || Self::match_static(pattern_segment, actual, specificity),
            |name| Self::bind_parameter(name, actual, parameters),
        )
    }

    fn match_static(pattern_segment: &str, actual: &str, specificity: &mut u32) -> Option<()> {
        if pattern_segment != actual {
            return None;
        }
        *specificity += 1;
        Some(())
    }

    fn bind_parameter(
        name: &str,
        actual: &str,
        parameters: &mut BTreeMap<String, String>,
    ) -> Option<()> {
        (1..=Self::MAX_PARAMETER_BYTES)
            .contains(&actual.len())
            .then_some(())?;
        let decoded = PercentText::decode(actual).and_then(Self::safe_text)?;
        parameters.insert(String::from(name), decoded);
        Some(())
    }

    fn safe_text(text: String) -> Option<String> {
        let faults = [
            [".", ".."].contains(&text.as_str()),
            text.contains(['/', '\\']),
            text.chars().any(char::is_control),
        ];
        (!faults.contains(&true)).then_some(text)
    }
}

#[must_use]
pub fn match_route<'a, I>(routes: I, path: &str) -> Option<RouteMatch>
where
    I: IntoIterator<Item = &'a str>,
{
    RouteMatch::most_specific(routes, path)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::{RouteMatch, RoutePath, match_route};

    #[test]
    fn a_route_path_becomes_an_internal_pattern() {
        assert_eq!(RoutePath::pattern("", "").as_deref(), Ok("/"));
        assert_eq!(RoutePath::pattern("/", "").as_deref(), Ok("/"));
        assert_eq!(RoutePath::pattern("/orders", "").as_deref(), Ok("/orders"));
        assert_eq!(RoutePath::pattern("/", "/echo").as_deref(), Ok("/echo"));
        assert_eq!(RoutePath::pattern("/", "/").as_deref(), Ok("/"));
        assert_eq!(
            RoutePath::pattern("/orders", "/{id}/lines").as_deref(),
            Ok("/orders/_id/lines")
        );
        assert_eq!(RoutePath::template("/orders/_id"), "/orders/{id}");
    }

    #[test]
    fn a_bad_route_path_is_explained() {
        let cases = [
            ("orders", "must start with '/'"),
            ("/orders/", "empty part"),
            ("/Orders", "lowercase letters"),
            ("/orders/{Id}", "path variable '{Id}'"),
            ("/a/{id}/b/{id}", "appears twice"),
            ("/_secret", "lowercase letters"),
        ];
        for (path, expected) in cases {
            let error = RoutePath::pattern("", path).expect_err(path);
            assert!(error.contains(expected), "{path}: {error}");
        }
    }

    #[test]
    fn a_root_base_keeps_the_checks_of_the_path() {
        for path in ["echo", "//echo", "/echo/"] {
            assert!(RoutePath::pattern("/", path).is_err(), "{path}");
        }
        assert!(RoutePath::pattern("/orders/", "/echo").is_err());
    }

    fn matched(path: &str) -> Option<RouteMatch> {
        let routes = [
            "/",
            "/items",
            "/items/_id",
            "/items/new",
            "/items/_id/reviews/_review",
        ];
        match_route(routes, path)
    }

    #[test]
    fn static_routes_win_over_dynamic_ones_in_the_same_position() {
        let new = matched("/items/new").expect("static match");
        assert_eq!(new.route, "/items/new");
        assert!(new.parameters.is_empty());

        let dynamic = matched("/items/42").expect("dynamic match");
        assert_eq!(dynamic.route, "/items/_id");
        assert_eq!(dynamic.parameters["id"], "42");
    }

    #[test]
    fn nested_parameters_bind_in_order() {
        let nested = matched("/items/42/reviews/7").expect("nested match");
        assert_eq!(nested.route, "/items/_id/reviews/_review");
        assert_eq!(nested.parameters["id"], "42");
        assert_eq!(nested.parameters["review"], "7");
    }

    #[test]
    fn index_and_trailing_slashes_resolve_to_one_route() {
        for path in ["/", "", "//"] {
            assert_eq!(matched(path).expect("index").route, "/");
        }
        assert_eq!(matched("/items/").expect("trailing").route, "/items");
    }

    #[test]
    fn parameters_are_percent_decoded() {
        let decoded = matched("/items/a%20b").expect("decoded");
        assert_eq!(decoded.parameters["id"], "a b");
    }

    #[test]
    fn traversal_and_control_characters_never_bind() {
        for path in [
            "/items/%2e%2e%2fetc",
            "/items/%2f",
            "/items/%5c",
            "/items/%00",
        ] {
            assert!(matched(path).is_none(), "{path} bound a parameter");
        }
        assert!(matched("/items/../secret").is_none());
    }

    #[test]
    fn a_parent_or_current_folder_never_binds_to_a_parameter() {
        for path in ["/items/..", "/items/.", "/items/%2e%2e", "/items/%2E."] {
            assert!(matched(path).is_none(), "{path} bound a parameter");
        }
        for (path, id) in [("/items/...", "..."), ("/items/a..b", "a..b")] {
            assert_eq!(matched(path).expect(path).parameters["id"], id);
        }
    }

    #[test]
    fn arity_and_unknown_paths_do_not_match() {
        assert!(matched("/items/42/extra").is_none());
        assert!(matched("/unknown").is_none());
        assert!(matched("/items/42/reviews").is_none());
    }

    #[test]
    fn oversized_paths_are_rejected() {
        let deep = format!("/{}", vec!["a"; 128].join("/"));
        assert!(matched(&deep).is_none());
        let long = format!("/items/{}", "x".repeat(2_048));
        assert!(matched(&long).is_none());
    }
}
