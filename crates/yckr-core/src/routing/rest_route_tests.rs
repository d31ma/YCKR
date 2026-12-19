#![allow(clippy::expect_used)]

use super::{RestRefusal, RouteMatch, RoutePath, match_route};

struct Files;

impl Files {
    const ROUTES: [&'static str; 6] = [
        "/files",
        "/files/_path...",
        "/files/new",
        "/files/_id/info",
        "/buckets/_bucket/_key...",
        "/buckets/_bucket/_key",
    ];

    fn find(path: &str) -> Option<Result<RouteMatch, RestRefusal>> {
        RouteMatch::find(Self::ROUTES, path)
    }

    fn matched(path: &str) -> RouteMatch {
        match_route(Self::ROUTES, path).expect(path)
    }

    fn refusal(path: &str) -> RestRefusal {
        assert!(match_route(Self::ROUTES, path).is_none(), "{path} matched");
        Self::find(path)
            .expect(path)
            .expect_err("the rest value is refused")
    }
}

#[test]
fn a_rest_variable_becomes_an_internal_pattern_and_back() {
    let pattern = RoutePath::pattern("/buckets/{bucket}", "/{key...}").expect("pattern");
    assert_eq!(pattern, "/buckets/_bucket/_key...");
    assert_eq!(RoutePath::template(&pattern), "/buckets/{bucket}/{key...}");
    assert_eq!(RoutePath::parameter_names(&pattern), ["bucket", "key"]);
    assert!(RoutePath::has_parameter(&pattern, "key"));
    assert!(!RoutePath::has_parameter(&pattern, "key..."));
    assert_eq!(
        RoutePath::pattern("", "/{path...}").as_deref(),
        Ok("/_path...")
    );
}

#[test]
fn a_misplaced_or_badly_named_rest_variable_is_explained() {
    let cases = [
        ("/files/{path...}/info", "must be the last part"),
        ("/files/{first...}/{second...}", "must be the last part"),
        ("/files/{path}/{path...}", "appears twice"),
        ("/files/{...}", "path variable '{...}'"),
        ("/files/{Path...}", "path variable '{Path...}'"),
        ("/files/{path....}", "path variable '{path....}'"),
        ("/files/{path..}", "path variable '{path..}'"),
        ("/files/path...", "lowercase letters"),
    ];
    for (path, expected) in cases {
        let error = RoutePath::pattern("", path).expect_err(path);
        assert!(error.contains(expected), "{path}: {error}");
    }
}

#[test]
fn a_rest_variable_takes_the_rest_of_the_path() {
    let cases = [
        ("/files/a", "a"),
        ("/files/a/b/c.txt", "a/b/c.txt"),
        ("/files/photos/", "photos/"),
        ("/files/a%20b/%C3%A9", "a b/\u{e9}"),
        ("/files/%252e%252e/a", "%2e%2e/a"),
        ("/files/..a/b../...", "..a/b../..."),
        ("/files/a/c:/b", "a/c:/b"),
        ("/files/new/b", "new/b"),
    ];
    for (path, value) in cases {
        let matched = Files::matched(path);
        assert_eq!(matched.route, "/files/_path...", "{path}");
        assert_eq!(matched.parameters["path"], value, "{path}");
    }
}

#[test]
fn a_rest_variable_follows_a_one_part_variable() {
    let matched = Files::matched("/buckets/photos/2026/12/a.jpg");
    assert_eq!(matched.route, "/buckets/_bucket/_key...");
    assert_eq!(matched.parameters["bucket"], "photos");
    assert_eq!(matched.parameters["key"], "2026/12/a.jpg");
    assert!(Files::find("/buckets/%2e%2e/a/b").is_none());
}

#[test]
fn exact_routes_and_one_part_variables_win_over_a_rest_variable() {
    let cases = [
        ("/files", "/files"),
        ("/files/", "/files"),
        ("/files/new", "/files/new"),
        ("/files/7/info", "/files/_id/info"),
        ("/buckets/photos/a", "/buckets/_bucket/_key"),
    ];
    for (path, route) in cases {
        assert_eq!(Files::matched(path).route, route, "{path}");
    }
}

#[test]
fn the_rest_route_with_more_parts_wins_in_any_order() {
    let routes = [
        "/_all...",
        "/files/_path...",
        "/files/_first/_rest...",
        "/_a/_b",
    ];
    let cases = [
        ("/files/a", "/files/_path..."),
        ("/files/a/b", "/files/_first/_rest..."),
        ("/other/a", "/_a/_b"),
        ("/other/a/b", "/_all..."),
    ];
    for (path, route) in cases {
        let forward = match_route(routes, path).expect(path);
        let backward = match_route(routes.into_iter().rev(), path).expect(path);
        assert_eq!(forward.route, route, "{path}");
        assert_eq!(backward.route, route, "{path}");
    }
}

#[test]
fn an_empty_rest_does_not_match() {
    for path in ["/files", "/files/"] {
        assert!(RouteMatch::find(["/files/_path..."], path).is_none());
    }
    for path in ["", "/"] {
        assert!(RouteMatch::find(["/_path..."], path).is_none());
    }
}

#[test]
fn an_unsafe_rest_value_is_refused_with_its_reason() {
    let cases = [
        ("/files/../secret", "'.' or '..'"),
        ("/files/a/..", "'.' or '..'"),
        ("/files/a/../", "'.' or '..'"),
        ("/files/a/./b", "'.' or '..'"),
        ("/files/a/%2e%2E/b", "'.' or '..'"),
        ("/files/a/.%2e", "'.' or '..'"),
        ("/files/a%2Fb", "encoded slash"),
        ("/files/%2e%2e%2fetc", "encoded slash"),
        ("/files/a%5Cb", "backslash"),
        ("/files/a\\b", "backslash"),
        ("/files/a%00b", "control character"),
        ("/files/a%0Ab/c", "control character"),
        ("/files/a//b", "empty part"),
        ("/files//a", "empty part"),
        ("/files/a//", "empty part"),
        ("/files/a%zz", "percent-encoded"),
        ("/files/a%2", "percent-encoded"),
        ("/files/%ff", "percent-encoded"),
        ("/files/C:/Windows", "drive letter"),
        ("/files/c%3A/x", "drive letter"),
        ("/files/c:x", "drive letter"),
    ];
    for (path, expected) in cases {
        let refusal = Files::refusal(path);
        assert_eq!(refusal.route, "/files/_path...", "{path}");
        assert_eq!(refusal.parameter, "path", "{path}");
        assert!(refusal.reason.contains(expected), "{path}: {refusal:?}");
    }
}

#[test]
fn a_refusal_names_the_parameter_in_one_sentence() {
    assert_eq!(
        Files::refusal("/files/a%5Cb").message(),
        "The path value 'path' may not have a backslash."
    );
}

#[test]
fn a_refused_rest_value_does_not_reach_a_wider_route() {
    let found = RouteMatch::find(["/_all...", "/files/_path..."], "/files/C:/x");
    let refusal = found.expect("route").expect_err("refused");
    assert_eq!(refusal.route, "/files/_path...");
}

#[test]
fn a_rest_value_may_have_1024_decoded_bytes_and_many_parts() {
    let longest = "x".repeat(1_024);
    let matched = Files::matched(&format!("/files/{longest}"));
    assert_eq!(matched.parameters["path"], longest);
    let encoded = "%20".repeat(1_024);
    let matched = Files::matched(&format!("/files/{encoded}"));
    assert_eq!(matched.parameters["path"].len(), 1_024);
    let deep = vec!["a"; 200].join("/");
    let matched = Files::matched(&format!("/files/{deep}"));
    assert_eq!(matched.parameters["path"], deep);
    let refusal = Files::refusal(&format!("/files/{longest}x"));
    assert!(refusal.reason.contains("1024 bytes"), "{refusal:?}");
}
