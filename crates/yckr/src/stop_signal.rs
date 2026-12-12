use std::task::{Context, Poll, Waker};

use tokio::sync::watch;

pub struct StopSignal {
    #[cfg(unix)]
    interrupt: tokio::signal::unix::Signal,
    #[cfg(unix)]
    terminate: tokio::signal::unix::Signal,
    #[cfg(windows)]
    interrupt: tokio::signal::windows::CtrlC,
    #[cfg(windows)]
    break_key: tokio::signal::windows::CtrlBreak,
    #[cfg(windows)]
    close: tokio::signal::windows::CtrlClose,
    external: Option<watch::Receiver<bool>>,
}

impl StopSignal {
    #[cfg(unix)]
    pub fn listen(external: Option<watch::Receiver<bool>>) -> Result<Self, String> {
        use tokio::signal::unix::{SignalKind, signal};
        let interrupt = signal(SignalKind::interrupt()).map_err(Self::failure)?;
        let terminate = signal(SignalKind::terminate()).map_err(Self::failure)?;
        Ok(Self {
            interrupt,
            terminate,
            external,
        })
    }

    #[cfg(windows)]
    pub fn listen(external: Option<watch::Receiver<bool>>) -> Result<Self, String> {
        use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close};
        let interrupt = ctrl_c().map_err(Self::failure)?;
        let break_key = ctrl_break().map_err(Self::failure)?;
        let close = ctrl_close().map_err(Self::failure)?;
        Ok(Self {
            interrupt,
            break_key,
            close,
            external,
        })
    }

    #[cfg(unix)]
    pub async fn received(&mut self) {
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.terminate.recv() => {}
            () = Self::external_stop(self.external.as_mut()) => {}
        }
    }

    #[cfg(windows)]
    pub async fn received(&mut self) {
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.break_key.recv() => {}
            _ = self.close.recv() => {}
            () = Self::external_stop(self.external.as_mut()) => {}
        }
    }

    #[cfg(unix)]
    pub async fn signalled(&mut self) {
        Self::forget_waiting(|context| self.interrupt.poll_recv(context));
        Self::forget_waiting(|context| self.terminate.poll_recv(context));
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.terminate.recv() => {}
        }
    }

    #[cfg(windows)]
    pub async fn signalled(&mut self) {
        Self::forget_waiting(|context| self.interrupt.poll_recv(context));
        Self::forget_waiting(|context| self.break_key.poll_recv(context));
        Self::forget_waiting(|context| self.close.poll_recv(context));
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.break_key.recv() => {}
            _ = self.close.recv() => {}
        }
    }

    fn forget_waiting(mut poll: impl FnMut(&mut Context<'_>) -> Poll<Option<()>>) {
        let mut context = Context::from_waker(Waker::noop());
        while poll(&mut context) == Poll::Ready(Some(())) {}
    }

    async fn external_stop(external: Option<&mut watch::Receiver<bool>>) {
        let Some(external) = external else {
            return std::future::pending().await;
        };
        if external.wait_for(|stop| *stop).await.is_err() {
            std::future::pending::<()>().await;
        }
    }

    fn failure(error: std::io::Error) -> String {
        format!("cannot listen for stop signals: {error}")
    }
}
