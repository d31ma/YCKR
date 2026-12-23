use yckr_core::plan::{Route, RouteParameter};

pub(super) struct JavaScriptValue;

impl JavaScriptValue {
    const ABSENT: &'static str = "undefined";

    pub(super) fn argument(route: &Route, parameter: &RouteParameter, index: usize) -> String {
        if Self::may_be_absent(route, parameter) {
            return format!("values[{index}] ?? {}", Self::ABSENT);
        }
        format!("values[{index}]")
    }

    fn may_be_absent(route: &Route, parameter: &RouteParameter) -> bool {
        [
            Self::names_absent(&parameter.type_text),
            Self::is_documented_optional(&route.documentation, &parameter.code_name),
        ]
        .contains(&true)
    }

    fn names_absent(type_text: &str) -> bool {
        type_text
            .split('|')
            .any(|member| member.trim() == Self::ABSENT)
    }

    fn is_documented_optional(documentation: &str, name: &str) -> bool {
        let forms = [format!("[{name}]"), format!("[{name}=")];
        documentation
            .lines()
            .filter(|line| line.contains("@param"))
            .any(|line| forms.iter().any(|form| line.contains(form)))
    }
}
