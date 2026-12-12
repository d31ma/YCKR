use serde_json::{Value, json};
use std::future::{Future, pending};
use std::io::{self, Write as _};
use std::pin::Pin;
use tokio::sync::oneshot;

use crate::forced_exit_hooks::ForcedExitHooks;
use crate::platform_signals::PlatformSignals;
use crate::signal_name::SignalName;
use crate::signal_registration::SignalRegistration;
use crate::signals_announcement::SignalsAnnouncement;
use yckr_core::running_groups::RunningGroups;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LongRunningCommand {
    Serve,
    Start,
    Preview,
    BundleWatch,
}

impl LongRunningCommand {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Serve => "serve",
            Self::Start => "start",
            Self::Preview => "preview",
            Self::BundleWatch => "bundle.watch",
        }
    }
}

#[must_use]
pub struct ShutdownSignals {
    requested: oneshot::Receiver<()>,
}

impl ShutdownSignals {
    pub fn install(command: LongRunningCommand) -> Self {
        install_with(
            command,
            PlatformSignals::register(),
            StderrEvents,
            ProcessExit,
        )
    }

    pub fn install_unannounced(command: LongRunningCommand) -> (Self, SignalsAnnouncement) {
        let (signals, events) = install_quietly(
            command,
            PlatformSignals::register(),
            StderrEvents,
            ProcessExit,
        );
        (signals, SignalsAnnouncement::new(events))
    }

    pub async fn wait(self) {
        if self.requested.await.is_err() {
            pending::<()>().await;
        }
    }
}

pub(crate) trait SignalSource: Send + 'static {
    fn registrations(&self) -> &[SignalRegistration];

    fn receive(&mut self) -> Pin<Box<dyn Future<Output = SignalName> + Send + '_>>;
}

impl SignalSource for PlatformSignals {
    fn registrations(&self) -> &[SignalRegistration] {
        self.registration_list()
    }

    fn receive(&mut self) -> Pin<Box<dyn Future<Output = SignalName> + Send + '_>> {
        Box::pin(self.next_signal())
    }
}

pub(crate) trait SignalEventWriter: Clone + Send + Sync + 'static {
    fn write(&self, event: &Value);
}

#[derive(Clone, Copy)]
pub(crate) struct StderrEvents;

impl SignalEventWriter for StderrEvents {
    fn write(&self, event: &Value) {
        let mut sorted = event.clone();
        sorted.sort_all_objects();
        let Ok(line) = serde_json::to_string(&sorted) else {
            return;
        };
        let stderr = io::stderr();
        let mut lock = stderr.lock();
        let _ = writeln!(lock, "{line}");
        let _ = lock.flush();
    }
}

trait ProcessTerminator: Send + 'static {
    fn exit(&self, code: i32);
}

struct ProcessExit;

impl ProcessTerminator for ProcessExit {
    fn exit(&self, code: i32) {
        ForcedExitHooks::run_all();
        RunningGroups::end_all();
        std::process::exit(code);
    }
}

fn install_with<S, W, P>(
    command: LongRunningCommand,
    source: S,
    writer: W,
    terminator: P,
) -> ShutdownSignals
where
    S: SignalSource,
    W: SignalEventWriter,
    P: ProcessTerminator,
{
    let announcer = writer.clone();
    let (signals, events) = install_quietly(command, source, writer, terminator);
    write_events(&announcer, &events);
    signals
}

pub(crate) fn write_events<W: SignalEventWriter>(writer: &W, events: &[Value]) {
    for event in events {
        writer.write(event);
    }
}

fn install_quietly<S, W, P>(
    command: LongRunningCommand,
    mut source: S,
    writer: W,
    terminator: P,
) -> (ShutdownSignals, Vec<Value>)
where
    S: SignalSource,
    W: SignalEventWriter,
    P: ProcessTerminator,
{
    let events = registration_events(command, source.registrations());
    let (requested, receiver) = oneshot::channel();
    tokio::spawn(async move {
        let first = source.receive().await;
        writer.write(&shutdown_event(
            "runtime.shutdown_requested",
            command,
            "signal",
            first,
        ));
        let _ = requested.send(());

        let second = source.receive().await;
        writer.write(&shutdown_event(
            "runtime.shutdown_forced",
            command,
            "repeated_signal",
            second,
        ));
        terminator.exit(second.forced_exit_code());
    });
    let signals = ShutdownSignals {
        requested: receiver,
    };
    (signals, events)
}

fn registration_events(
    command: LongRunningCommand,
    registrations: &[SignalRegistration],
) -> Vec<Value> {
    let mut events = Vec::new();
    for registration in registrations {
        let Some(failure) = &registration.failure else {
            continue;
        };
        events.push(json!({
            "event": "runtime.signal_handler_unavailable",
            "event_version": 1,
            "command": command.as_str(),
            "platform": std::env::consts::OS,
            "signal": registration.signal.as_str(),
            "error_kind": failure.error_kind,
            "raw_os_error": failure.raw_os_error,
        }));
    }
    let installed = registrations
        .iter()
        .filter(|registration| registration.failure.is_none())
        .map(|registration| registration.signal.as_str())
        .collect::<Vec<_>>();
    let unavailable = registrations
        .iter()
        .filter(|registration| registration.failure.is_some())
        .map(|registration| registration.signal.as_str())
        .collect::<Vec<_>>();
    events.push(json!({
        "event": "runtime.signal_handlers_ready",
        "event_version": 1,
        "command": command.as_str(),
        "platform": std::env::consts::OS,
        "installed": installed,
        "unavailable": unavailable,
    }));
    events
}

fn shutdown_event(
    event: &str,
    command: LongRunningCommand,
    reason: &str,
    signal: SignalName,
) -> Value {
    json!({
        "event": event,
        "event_version": 1,
        "command": command.as_str(),
        "platform": std::env::consts::OS,
        "reason": reason,
        "signal": signal.as_str(),
        "signal_code": signal.code(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::sync::mpsc;

    struct FakeSignals {
        registrations: Vec<SignalRegistration>,
        receiver: mpsc::UnboundedReceiver<SignalName>,
    }

    impl SignalSource for FakeSignals {
        fn registrations(&self) -> &[SignalRegistration] {
            &self.registrations
        }

        fn receive(&mut self) -> Pin<Box<dyn Future<Output = SignalName> + Send + '_>> {
            Box::pin(async move {
                loop {
                    if let Some(signal) = self.receiver.recv().await {
                        return signal;
                    }
                    pending::<()>().await;
                }
            })
        }
    }

    #[derive(Clone, Default)]
    struct RecordingEvents(Arc<Mutex<Vec<Value>>>);

    impl SignalEventWriter for RecordingEvents {
        fn write(&self, event: &Value) {
            self.0.lock().expect("events lock").push(event.clone());
        }
    }

    #[derive(Clone, Default)]
    struct RecordingExit(Arc<Mutex<Vec<i32>>>);

    impl ProcessTerminator for RecordingExit {
        fn exit(&self, code: i32) {
            self.0.lock().expect("exit lock").push(code);
        }
    }

    fn installed() -> Vec<SignalRegistration> {
        vec![
            SignalRegistration::installed(primary_signal()),
            SignalRegistration::installed(secondary_signal()),
        ]
    }

    #[cfg(unix)]
    const fn primary_signal() -> SignalName {
        SignalName::SigInt
    }

    #[cfg(windows)]
    const fn primary_signal() -> SignalName {
        SignalName::CtrlC
    }

    #[cfg(unix)]
    const fn secondary_signal() -> SignalName {
        SignalName::SigTerm
    }

    #[cfg(windows)]
    const fn secondary_signal() -> SignalName {
        SignalName::CtrlBreak
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn windows_registers_console_close_logoff_and_shutdown_too() {
        let source = crate::platform_signals::PlatformSignals::register();
        let names: Vec<&str> = source
            .registrations()
            .iter()
            .map(|registration| registration.signal.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "CTRL_C",
                "CTRL_BREAK",
                "CTRL_CLOSE",
                "CTRL_LOGOFF",
                "CTRL_SHUTDOWN"
            ]
        );
    }

    #[tokio::test]
    async fn registration_failure_is_reported_without_requesting_shutdown() {
        let (sender, receiver) = mpsc::unbounded_channel();
        let registrations = vec![
            SignalRegistration::installed(primary_signal()),
            SignalRegistration::unavailable(
                secondary_signal(),
                &io::Error::other("synthetic registration failure"),
            ),
        ];
        let events = RecordingEvents::default();
        let shutdown = install_with(
            LongRunningCommand::Serve,
            FakeSignals {
                registrations,
                receiver,
            },
            events.clone(),
            RecordingExit::default(),
        );
        {
            let recorded = events.0.lock().expect("events lock");
            assert_eq!(recorded.len(), 2);
            assert_eq!(recorded[0]["event"], "runtime.signal_handler_unavailable");
            assert_eq!(recorded[1]["installed"], json!([primary_signal().as_str()]));
            assert_eq!(
                recorded[1]["unavailable"],
                json!([secondary_signal().as_str()])
            );
        }

        let mut waiting = Box::pin(shutdown.wait());
        tokio::select! {
            () = &mut waiting => panic!("registration failure requested shutdown"),
            () = tokio::task::yield_now() => {}
        }
        sender.send(primary_signal()).expect("first signal");
        waiting.await;
    }

    #[tokio::test]
    async fn a_second_signal_uses_the_documented_forced_exit_policy() {
        let (sender, receiver) = mpsc::unbounded_channel();
        let events = RecordingEvents::default();
        let exits = RecordingExit::default();
        let shutdown = install_with(
            LongRunningCommand::Preview,
            FakeSignals {
                registrations: installed(),
                receiver,
            },
            events.clone(),
            exits.clone(),
        );

        sender.send(secondary_signal()).expect("first signal");
        shutdown.wait().await;
        sender.send(primary_signal()).expect("second signal");
        for _ in 0..100 {
            if !exits.0.lock().expect("exit lock").is_empty() {
                break;
            }
            tokio::task::yield_now().await;
        }

        assert_eq!(
            *exits.0.lock().expect("exit lock"),
            vec![primary_signal().forced_exit_code()]
        );
        let recorded = events.0.lock().expect("events lock");
        assert_eq!(recorded[1]["event"], "runtime.shutdown_requested");
        assert_eq!(recorded[1]["signal"], secondary_signal().as_str());
        assert_eq!(recorded[2]["event"], "runtime.shutdown_forced");
        assert_eq!(recorded[2]["signal"], primary_signal().as_str());
    }

    #[tokio::test]
    async fn no_registered_signal_keeps_the_command_available() {
        let (_sender, receiver) = mpsc::unbounded_channel();
        let unavailable = |signal| {
            SignalRegistration::unavailable(
                signal,
                &io::Error::other("synthetic registration failure"),
            )
        };
        let shutdown = install_with(
            LongRunningCommand::BundleWatch,
            FakeSignals {
                registrations: vec![
                    unavailable(primary_signal()),
                    unavailable(secondary_signal()),
                ],
                receiver,
            },
            RecordingEvents::default(),
            RecordingExit::default(),
        );
        let mut waiting = Box::pin(shutdown.wait());
        tokio::select! {
            () = &mut waiting => panic!("total registration failure requested shutdown"),
            () = tokio::task::yield_now() => {}
        }
    }

    #[tokio::test]
    async fn a_closed_monitor_never_becomes_a_shutdown_request() {
        let (sender, receiver) = oneshot::channel();
        drop(sender);
        let shutdown = ShutdownSignals {
            requested: receiver,
        };
        let mut waiting = Box::pin(shutdown.wait());
        tokio::select! {
            () = &mut waiting => panic!("closed monitor requested shutdown"),
            () = tokio::task::yield_now() => {}
        }
    }
}
