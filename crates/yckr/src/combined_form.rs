use yckr_contracts::{LauncherCommands, LauncherFlags, LauncherRefusals};

use crate::launch_arguments::LaunchArguments;

pub struct CombinedForm;

impl CombinedForm {
    const BACKEND_COMMAND: &'static str = "serve";
    const PREVIEW: &'static str = "preview";
    const OPTION_MARK: char = '-';
    const BARE_COMMAND: &'static str = "doctor";
    const MODE_VARIABLE: &'static str = "NODE_ENV";
    const PRODUCTION_MODE: &'static str = "production";

    pub fn requested(args: &[String]) -> bool {
        let args = LaunchArguments::for_launcher(args);
        Self::has(args, LauncherFlags::FRONTEND) && Self::has(args, LauncherFlags::BACKEND)
    }

    pub fn bare_doctor(args: &[String], product_flags: &[&str]) -> bool {
        let named = Self::names_a_product(LaunchArguments::for_launcher(args), product_flags);
        let command = Self::first_command(args, product_flags);
        Self::is_bare(named, command.as_deref())
    }

    pub fn refusal(rest: &[String]) -> Option<&'static str> {
        let command = rest.first().map_or("", String::as_str);
        Self::command_refusal(command)
            .or_else(|| Self::flag_refusal(rest))
            .or_else(Self::environment_refusal)
            .or_else(|| Self::static_preview_refusal(command, rest))
    }

    pub fn runs_in_sequence(rest: &[String]) -> bool {
        rest.first()
            .is_some_and(|command| LauncherCommands::runs_in_sequence(command))
    }

    pub fn backend_arguments(rest: &[String]) -> Vec<String> {
        let root = rest
            .get(1)
            .filter(|argument| !argument.starts_with(Self::OPTION_MARK));
        std::iter::once(String::from(Self::BACKEND_COMMAND))
            .chain(root.cloned())
            .collect()
    }

    fn command_refusal(command: &str) -> Option<&'static str> {
        if LauncherCommands::is_combined(command) {
            return None;
        }
        Some(LauncherRefusals::COMBINED_COMMAND)
    }

    fn flag_refusal(rest: &[String]) -> Option<&'static str> {
        Self::has(rest, LauncherFlags::PRODUCTION).then_some(LauncherRefusals::COMBINED_PRODUCTION)
    }

    fn environment_refusal() -> Option<&'static str> {
        Self::production_environment().then_some(LauncherRefusals::COMBINED_NODE_ENV_PRODUCTION)
    }

    fn production_environment() -> bool {
        std::env::var(Self::MODE_VARIABLE).is_ok_and(|mode| mode == Self::PRODUCTION_MODE)
    }

    fn static_preview_refusal(command: &str, rest: &[String]) -> Option<&'static str> {
        let static_preview = command == Self::PREVIEW && Self::has(rest, LauncherFlags::STATIC);
        static_preview.then_some(LauncherRefusals::COMBINED_STATIC)
    }

    fn has(args: &[String], flag: &str) -> bool {
        args.iter().any(|argument| argument == flag)
    }

    fn is_bare(named: bool, command: Option<&str>) -> bool {
        !named && command == Some(Self::BARE_COMMAND)
    }

    fn names_a_product(args: &[String], product_flags: &[&str]) -> bool {
        product_flags
            .iter()
            .any(|flag| Self::has(args, &format!("--{flag}")))
    }

    fn first_command(args: &[String], product_flags: &[&str]) -> Option<String> {
        let mut rest = args.to_vec();
        for flag in product_flags {
            rest = Self::without_launcher_flags(&rest, flag)?;
        }
        rest.into_iter().next()
    }

    fn without_launcher_flags(args: &[String], flag: &str) -> Option<Vec<String>> {
        LaunchArguments::parse(args, flag)
            .ok()
            .map(|parsed| parsed.rest)
    }
}

#[cfg(test)]
mod tests {
    use super::CombinedForm;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn both_product_flags_ask_for_the_combined_form() {
        assert!(CombinedForm::requested(&words("--kw --k serve .")));
        assert!(!CombinedForm::requested(&words("--kw serve .")));
        assert!(!CombinedForm::requested(&words("--k serve .")));
        assert!(!CombinedForm::requested(&words("--kw build -- --k")));
    }

    #[test]
    fn only_doctor_without_a_product_flag_is_a_bare_doctor() {
        let flags = ["kw", "k", "b"];
        assert!(CombinedForm::bare_doctor(&words("doctor ."), &flags));
        assert!(CombinedForm::bare_doctor(
            &words("--quiet --kw-version 1.0 --k-version 2.0 doctor . --fix"),
            &flags
        ));
        assert!(!CombinedForm::bare_doctor(&words("serve ."), &flags));
        assert!(!CombinedForm::bare_doctor(&words("--b doctor ."), &flags));
        assert!(!CombinedForm::bare_doctor(&words("--kw doctor ."), &flags));
        assert!(!CombinedForm::bare_doctor(&words(". doctor"), &flags));
        assert!(CombinedForm::bare_doctor(&words("doctor . -- --b"), &flags));
    }

    #[test]
    fn a_command_outside_the_list_is_refused() {
        assert!(CombinedForm::refusal(&words("build .")).is_some());
        assert!(CombinedForm::refusal(&words("serve .")).is_none());
        assert!(CombinedForm::refusal(&words("doctor .")).is_none());
    }

    #[test]
    fn production_and_static_preview_are_refused() {
        assert!(CombinedForm::refusal(&words("start . --production")).is_some());
        assert!(CombinedForm::refusal(&words("preview . --static")).is_some());
        assert!(CombinedForm::refusal(&words("serve . --static")).is_none());
    }

    #[test]
    fn the_backend_serves_the_same_root() {
        assert_eq!(
            CombinedForm::backend_arguments(&words("dev ./shop --open")),
            words("serve ./shop")
        );
        assert_eq!(
            CombinedForm::backend_arguments(&words("dev --open")),
            words("serve")
        );
    }

    #[test]
    fn test_and_doctor_run_in_sequence() {
        assert!(CombinedForm::runs_in_sequence(&words("test .")));
        assert!(!CombinedForm::runs_in_sequence(&words("serve .")));
    }
}
