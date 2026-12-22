use crate::route_access::RouteAccess;

pub struct OutgoingHostsRule;

impl OutgoingHostsRule {
    pub const VERBS: [&'static str; 4] = ["PostRoute", "PutRoute", "PatchRoute", "DeleteRoute"];
    const QUOTES: [char; 2] = ['"', '\''];
    const LIST_STARTS: [&'static str; 16] = [
        "[]",
        "std::vector<",
        "Array<",
        "ReadonlyArray<",
        "List<",
        "IList<",
        "IReadOnlyList<",
        "IEnumerable<",
        "Iterable<",
        "list[",
        "List[",
        "Vec<",
        "FSharpList<",
        "list<",
        "non-empty-list<",
        "array<",
    ];
    const LIST_ENDS: [&'static str; 2] = ["[]", "list"];
    const PLAIN_LISTS: [&'static str; 4] = ["", "array", "list", "Array"];
    const GO: &'static str = "go";
    const GO_LIST_START: &'static str = "[]";
    const GO_ERROR_START: &'static str = "(";
    const GO_ERROR_END: &'static str = ",error)";

    #[must_use]
    pub fn group_name(arguments: &str) -> Option<String> {
        Self::unquoted(arguments.trim())
            .filter(|name| !name.is_empty())
            .filter(|name| Self::is_plain_name(name))
            .map(str::to_owned)
    }

    #[must_use]
    pub fn returns_list(returns: &str) -> bool {
        let written: String = returns.split_whitespace().collect();
        let checks = [
            Self::PLAIN_LISTS.contains(&written.as_str()),
            Self::starts_as_list(&written),
            Self::ends_as_list(&written),
        ];
        checks.contains(&true)
    }

    #[must_use]
    pub fn returns_list_in(extension: &str, returns: &str) -> bool {
        let checks = [
            Self::returns_list(returns),
            Self::is_go(extension) & Self::returns_go_list_and_error(returns),
        ];
        checks.contains(&true)
    }

    #[must_use]
    pub fn is_go(extension: &str) -> bool {
        extension == Self::GO
    }

    #[must_use]
    pub fn may_change(access: &RouteAccess) -> bool {
        !access.roles().is_empty()
    }

    fn returns_go_list_and_error(returns: &str) -> bool {
        let written: String = returns.split_whitespace().collect();
        written
            .strip_prefix(Self::GO_ERROR_START)
            .and_then(|rest| rest.strip_suffix(Self::GO_ERROR_END))
            .and_then(|list| list.strip_prefix(Self::GO_LIST_START))
            .is_some_and(Self::is_one_go_type)
    }

    fn is_one_go_type(written: &str) -> bool {
        !written.is_empty() && !written.contains(',')
    }

    fn unquoted(text: &str) -> Option<&str> {
        Self::QUOTES
            .iter()
            .find_map(|quote| text.strip_prefix(*quote)?.strip_suffix(*quote))
    }

    fn is_plain_name(name: &str) -> bool {
        name.bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    }

    fn starts_as_list(written: &str) -> bool {
        Self::LIST_STARTS
            .iter()
            .any(|start| written.starts_with(start))
    }

    fn ends_as_list(written: &str) -> bool {
        Self::LIST_ENDS.iter().any(|end| written.ends_with(end))
    }
}

#[cfg(test)]
mod tests {
    use super::OutgoingHostsRule;
    use crate::route_access::RouteAccess;

    #[test]
    fn a_group_name_is_quoted_lowercase_text() {
        assert_eq!(
            OutgoingHostsRule::group_name(" \"buckets2\" ").as_deref(),
            Some("buckets2")
        );
        assert_eq!(
            OutgoingHostsRule::group_name("'buckets'").as_deref(),
            Some("buckets")
        );
    }

    #[test]
    fn a_wrong_group_name_is_not_read() {
        for written in ["", "\"\"", "\"Buckets\"", "buckets", "\"a-b\""] {
            assert_eq!(OutgoingHostsRule::group_name(written), None, "{written}");
        }
    }

    #[test]
    fn list_types_of_each_language_are_lists() {
        for written in [
            "OutgoingHost[]",
            "Array<OutgoingHost>",
            "List<OutgoingHost>",
            "list[OutgoingHost]",
            "Vec<OutgoingHost>",
            "std::vector<OutgoingHost>",
            "[]OutgoingHost",
            "OutgoingHost list",
            "FSharpList<OutgoingHost>",
            "list<OutgoingHost>",
            "non-empty-list<OutgoingHost>",
            "array<OutgoingHost>",
            "array",
            "",
        ] {
            assert!(OutgoingHostsRule::returns_list(written), "{written}");
        }
    }

    #[test]
    fn other_types_are_not_lists() {
        for written in ["string", "OutgoingHost", "Map<String, String>", "void"] {
            assert!(!OutgoingHostsRule::returns_list(written), "{written}");
        }
    }

    #[test]
    fn a_go_list_with_an_error_is_a_list_in_go() {
        for written in ["([]OutgoingHost, error)", "( []OutgoingHost ,error )"] {
            assert!(
                OutgoingHostsRule::returns_list_in("go", written),
                "{written}"
            );
        }
    }

    #[test]
    fn a_go_error_form_without_a_list_is_refused() {
        for written in [
            "(string, error)",
            "(OutgoingHost, error)",
            "(map[string]OutgoingHost, error)",
            "([]OutgoingHost, int, error)",
            "([]OutgoingHost, string)",
            "([], error)",
        ] {
            assert!(
                !OutgoingHostsRule::returns_list_in("go", written),
                "{written}"
            );
        }
    }

    #[test]
    fn other_languages_keep_the_plain_list_rule() {
        for extension in ["ts", "py", "rs", "cs", "java", "kt", "dart", "rb", "php"] {
            assert!(
                !OutgoingHostsRule::returns_list_in(extension, "([]OutgoingHost, error)"),
                "{extension}"
            );
            assert!(
                OutgoingHostsRule::returns_list_in(extension, "List<OutgoingHost>"),
                "{extension}"
            );
        }
        assert!(OutgoingHostsRule::returns_list_in("go", "[]OutgoingHost"));
    }

    #[test]
    fn only_a_role_may_change_outgoing_hosts() {
        let allow = RouteAccess::Allow(vec![String::from("Admin")]);
        assert!(OutgoingHostsRule::may_change(&allow));
        assert!(!OutgoingHostsRule::may_change(&RouteAccess::Public));
        assert!(!OutgoingHostsRule::may_change(&RouteAccess::SignedIn));
        assert!(!OutgoingHostsRule::may_change(&RouteAccess::Missing));
    }
}
