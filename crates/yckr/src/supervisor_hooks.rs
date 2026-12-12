use tokio::sync::watch;

#[derive(Default)]
pub struct SupervisorHooks {
    pub ready: Option<watch::Sender<Option<String>>>,
    pub stop: Option<watch::Receiver<bool>>,
    pub keep_trying: bool,
}
