use crate::CliFailure;
use crate::signal_name::SignalName;
use crate::signal_registration::SignalRegistration;
use crate::stop_event::StopEvent;
use std::future::{Future, pending};
use std::io;
use std::pin::Pin;
use yckr_core::failure::Failure;

pub struct PlatformSignals {
    registrations: Vec<SignalRegistration>,
    #[cfg(unix)]
    sigint: Option<tokio::signal::unix::Signal>,
    #[cfg(unix)]
    sigterm: Option<tokio::signal::unix::Signal>,
    #[cfg(windows)]
    ctrl_c: Option<tokio::signal::windows::CtrlC>,
    #[cfg(windows)]
    ctrl_break: Option<tokio::signal::windows::CtrlBreak>,
    #[cfg(windows)]
    ctrl_close: Option<tokio::signal::windows::CtrlClose>,
    #[cfg(windows)]
    ctrl_logoff: Option<tokio::signal::windows::CtrlLogoff>,
    #[cfg(windows)]
    ctrl_shutdown: Option<tokio::signal::windows::CtrlShutdown>,
}

impl PlatformSignals {
    const SIGNALS_UNAVAILABLE: u16 = 2114;
    const UNAVAILABLE_HELP: &'static str = "The command stops cleanly only when it can listen for stop signals. Check that this process may install signal handlers, then run the command again.";

    pub fn listen() -> Result<Self, Failure> {
        let signals = Self::register();
        Self::listening(signals)
    }

    pub async fn received(&mut self) {
        let _signal = self.receive_platform().await;
    }

    pub async fn next_stop(&mut self) -> StopEvent {
        let signal = self.receive_platform().await;
        StopEvent::new(signal)
    }

    pub async fn terminate_requested(&mut self) -> bool {
        let signal = self.receive_platform().await;
        Self::terminates(signal)
    }

    fn listening(signals: Self) -> Result<Self, Failure> {
        let Some(reason) = Self::first_unavailable(&signals.registrations) else {
            return Ok(signals);
        };
        Err(CliFailure::create(
            Self::SIGNALS_UNAVAILABLE,
            format!("Cannot listen for stop signals: {reason}"),
            Self::UNAVAILABLE_HELP,
        ))
    }

    fn first_unavailable(registrations: &[SignalRegistration]) -> Option<String> {
        registrations.iter().find_map(Self::described)
    }

    fn described(registration: &SignalRegistration) -> Option<String> {
        let failure = registration.failure.as_ref()?;
        Some(format!(
            "{}: {}",
            registration.signal.as_str(),
            failure.error_kind
        ))
    }

    #[cfg(unix)]
    const fn terminates(signal: SignalName) -> bool {
        matches!(signal, SignalName::SigTerm)
    }

    #[cfg(not(unix))]
    const fn terminates(_signal: SignalName) -> bool {
        false
    }

    #[cfg(unix)]
    #[must_use]
    pub fn register() -> Self {
        use tokio::signal::unix::{SignalKind, signal};

        let (sigint, sigint_registration) =
            Self::registration(SignalName::SigInt, signal(SignalKind::interrupt()));
        let (sigterm, sigterm_registration) =
            Self::registration(SignalName::SigTerm, signal(SignalKind::terminate()));
        Self {
            registrations: vec![sigint_registration, sigterm_registration],
            sigint,
            sigterm,
        }
    }

    #[cfg(windows)]
    #[must_use]
    pub fn register() -> Self {
        use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_logoff, ctrl_shutdown};

        let (ctrl_c, ctrl_c_registration) = Self::registration(SignalName::CtrlC, ctrl_c());
        let (ctrl_break, ctrl_break_registration) =
            Self::registration(SignalName::CtrlBreak, ctrl_break());
        let (ctrl_close, ctrl_close_registration) =
            Self::registration(SignalName::CtrlClose, ctrl_close());
        let (ctrl_logoff, ctrl_logoff_registration) =
            Self::registration(SignalName::CtrlLogoff, ctrl_logoff());
        let (ctrl_shutdown, ctrl_shutdown_registration) =
            Self::registration(SignalName::CtrlShutdown, ctrl_shutdown());
        Self {
            registrations: vec![
                ctrl_c_registration,
                ctrl_break_registration,
                ctrl_close_registration,
                ctrl_logoff_registration,
                ctrl_shutdown_registration,
            ],
            ctrl_c,
            ctrl_break,
            ctrl_close,
            ctrl_logoff,
            ctrl_shutdown,
        }
    }

    #[cfg(unix)]
    async fn receive_platform(&mut self) -> SignalName {
        tokio::select! {
            () = Self::receive_signal(&mut self.sigint, |signal| Box::pin(signal.recv())) => SignalName::SigInt,
            () = Self::receive_signal(&mut self.sigterm, |signal| Box::pin(signal.recv())) => SignalName::SigTerm,
        }
    }

    #[cfg(windows)]
    async fn receive_platform(&mut self) -> SignalName {
        tokio::select! {
            () = Self::receive_signal(&mut self.ctrl_c, |event| Box::pin(event.recv())) => SignalName::CtrlC,
            () = Self::receive_signal(&mut self.ctrl_break, |event| Box::pin(event.recv())) => SignalName::CtrlBreak,
            () = Self::receive_signal(&mut self.ctrl_close, |event| Box::pin(event.recv())) => SignalName::CtrlClose,
            () = Self::receive_signal(&mut self.ctrl_logoff, |event| Box::pin(event.recv())) => SignalName::CtrlLogoff,
            () = Self::receive_signal(&mut self.ctrl_shutdown, |event| Box::pin(event.recv())) => SignalName::CtrlShutdown,
        }
    }

    pub(crate) fn registration_list(&self) -> &[SignalRegistration] {
        &self.registrations
    }

    pub(crate) async fn next_signal(&mut self) -> SignalName {
        self.receive_platform().await
    }

    fn registration<T>(
        signal: SignalName,
        result: io::Result<T>,
    ) -> (Option<T>, SignalRegistration) {
        match result {
            Ok(receiver) => (Some(receiver), SignalRegistration::installed(signal)),
            Err(error) => (None, SignalRegistration::unavailable(signal, &error)),
        }
    }

    #[allow(clippy::type_complexity)]
    async fn receive_signal<Event>(
        receiver: &mut Option<Event>,
        next: for<'event> fn(
            &'event mut Event,
        ) -> Pin<Box<dyn Future<Output = Option<()>> + Send + 'event>>,
    ) {
        let Some(receiver) = receiver else {
            pending::<()>().await;
            return;
        };
        if next(receiver).await.is_none() {
            pending::<()>().await;
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::PlatformSignals;
    use std::error::Error;
    use std::process::Command;
    use std::time::Duration;

    const BOUND: Duration = Duration::from_secs(10);

    fn send_to_self(signal: &str) -> Result<(), Box<dyn Error>> {
        let status = Command::new("/bin/kill")
            .args([format!("-{signal}"), std::process::id().to_string()])
            .status()?;
        assert!(status.success(), "kill -{signal} failed");
        Ok(())
    }

    #[tokio::test]
    async fn listening_tells_an_interrupt_from_a_terminate_request() -> Result<(), Box<dyn Error>> {
        let mut signals =
            PlatformSignals::listen().map_err(|failure| format!("listen failed: {failure:?}"))?;
        send_to_self("INT")?;
        let interrupt = tokio::time::timeout(BOUND, signals.terminate_requested()).await?;
        assert!(!interrupt, "SIGINT is not a terminate request");
        send_to_self("TERM")?;
        let terminate = tokio::time::timeout(BOUND, signals.terminate_requested()).await?;
        assert!(terminate, "SIGTERM is a terminate request");
        send_to_self("INT")?;
        tokio::time::timeout(BOUND, signals.received()).await?;
        Ok(())
    }
}
