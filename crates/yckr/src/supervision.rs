use yckr_contracts::LauncherCommands;

use crate::static_preview::StaticPreview;

pub struct Supervision;

impl Supervision {
    const FRONTEND_FLAG: &'static str = "kw";
    const BACKEND_FLAG: &'static str = "k";

    pub fn applies(flag: &str, arguments: &[String]) -> bool {
        Self::starts_long_running(flag, arguments) && !StaticPreview::requested(arguments)
    }

    fn starts_long_running(flag: &str, arguments: &[String]) -> bool {
        arguments
            .first()
            .is_some_and(|command| Self::long_running(flag, command))
    }

    fn long_running(flag: &str, command: &str) -> bool {
        match flag {
            Self::FRONTEND_FLAG => {
                LauncherCommands::FRONTEND_LONG_RUNNING_COMMANDS.contains(&command)
            }
            Self::BACKEND_FLAG => {
                LauncherCommands::BACKEND_LONG_RUNNING_COMMANDS.contains(&command)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Supervision;

    fn applies(flag: &str, text: &str) -> bool {
        let words: Vec<String> = text.split_whitespace().map(String::from).collect();
        Supervision::applies(flag, &words)
    }

    #[test]
    fn long_running_commands_are_supervised() {
        assert!(applies("kw", "serve ."));
        assert!(applies("kw", "preview ."));
        assert!(applies("k", "serve ."));
        assert!(!applies("kw", "build ."));
        assert!(!applies("k", "preview ."));
        assert!(!applies("kw", ""));
    }

    #[test]
    fn only_a_static_preview_is_not_supervised() {
        assert!(!applies("kw", "preview . --static"));
        assert!(!applies("kw", "preview --static --port 0"));
        assert!(applies("kw", "serve . --static"));
        assert!(applies("kw", "preview . -- --static"));
    }
}
