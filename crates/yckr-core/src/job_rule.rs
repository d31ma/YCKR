use crate::outgoing_hosts_rule::OutgoingHostsRule;

pub struct JobRule;

impl JobRule {
    pub const VERBS: [&'static str; 4] = OutgoingHostsRule::VERBS;
    const TEXT: [&'static str; 9] = [
        "",
        "string",
        "String",
        "str",
        "&str",
        "string?",
        "String?",
        "std::string",
        "Promise<string>",
    ];
    const NOTHING: [&'static str; 8] = [
        "void",
        "None",
        "Unit",
        "unit",
        "()",
        "nil",
        "Promise<void>",
        "Task",
    ];

    #[must_use]
    pub fn job_name(arguments: &str) -> Option<String> {
        OutgoingHostsRule::group_name(arguments)
    }

    #[must_use]
    pub fn returns_text(returns: &str) -> bool {
        Self::TEXT.contains(&Self::written(returns).as_str())
    }

    #[must_use]
    pub fn returns_value(returns: &str) -> bool {
        !Self::NOTHING.contains(&Self::written(returns).as_str())
    }

    fn written(returns: &str) -> String {
        returns.split_whitespace().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::JobRule;

    #[test]
    fn a_job_name_is_lowercase_letters_and_digits_in_quotes() {
        assert_eq!(JobRule::job_name("\"mirror2\"").as_deref(), Some("mirror2"));
        assert_eq!(JobRule::job_name("mirror"), None);
        assert_eq!(JobRule::job_name("\"Mirror\""), None);
        assert_eq!(JobRule::job_name("\"\""), None);
    }

    #[test]
    fn a_stopper_returns_text_or_has_no_written_type() {
        assert!(JobRule::returns_text("string"));
        assert!(JobRule::returns_text("String"));
        assert!(JobRule::returns_text(""));
        assert!(JobRule::returns_text("std::string"));
        assert!(!JobRule::returns_text("int"));
        assert!(!JobRule::returns_text("Mirror"));
    }

    #[test]
    fn a_starter_returns_a_value() {
        assert!(JobRule::returns_value("MirrorInput"));
        assert!(JobRule::returns_value(""));
        assert!(!JobRule::returns_value("void"));
        assert!(!JobRule::returns_value("None"));
        assert!(!JobRule::returns_value("()"));
    }
}
