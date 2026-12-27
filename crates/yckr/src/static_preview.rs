use yckr_contracts::LauncherFlags;

use crate::launch_arguments::LaunchArguments;

pub struct StaticPreview;

impl StaticPreview {
    const COMMAND: &'static str = "preview";

    pub fn requested(arguments: &[String]) -> bool {
        Self::is_preview(arguments) && Self::is_static(arguments)
    }

    fn is_preview(arguments: &[String]) -> bool {
        arguments
            .first()
            .is_some_and(|command| command == Self::COMMAND)
    }

    fn is_static(arguments: &[String]) -> bool {
        LaunchArguments::for_launcher(arguments)
            .iter()
            .any(|argument| argument == LauncherFlags::STATIC)
    }
}
