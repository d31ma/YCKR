use yckr_contracts::LauncherMessage;

#[derive(Debug)]
pub(crate) enum LinkStep {
    Reply(LauncherMessage),
    Stopping,
    InputClosed,
}
