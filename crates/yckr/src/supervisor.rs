use std::process::ExitCode;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;
use yckr_contracts::{
    LauncherFlags, LauncherMessage, LauncherShutdown, ProductEvent, ProductName, ProductState,
};

use crate::control_connection::ControlConnection;
use crate::control_message::ControlMessage;
use crate::control_token::ControlToken;
use crate::product_exit::ProductExit;
use crate::product_process::ProductProcess;
use crate::restart_policy::RestartPolicy;
use crate::run_end::RunEnd;
use crate::start_deadline::StartDeadline;
use crate::started::Started;
use crate::status_lines::StatusLines;
use crate::status_poll::StatusPoll;
use crate::stop_end::StopEnd;
use crate::stop_signal::StopSignal;
use crate::supervised_product::SupervisedProduct;
use crate::supervision_end::SupervisionEnd;
use crate::supervisor_hooks::SupervisorHooks;

pub struct Supervisor {
    product: SupervisedProduct,
    lines: StatusLines,
    restarts: RestartPolicy,
    port: Option<u16>,
    ready: Option<watch::Sender<Option<String>>>,
    external_stop: Option<watch::Receiver<bool>>,
    keep_trying: bool,
    ever_ready: bool,
}

impl Supervisor {
    const STOP_WAIT: Duration = Duration::from_millis(
        LauncherShutdown::GRACE_MS as u64 + LauncherShutdown::KILL_AFTER_GRACE_MS as u64,
    );
    const QUIET_STOP_CODE: u8 = 0;
    const FORCED_STOP_CODE: u8 = 130;

    pub fn run(product: SupervisedProduct) -> ExitCode {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        runtime.map_or_else(
            |error| Self::fail(&format!("cannot start the supervisor: {error}")),
            |runtime| {
                let supervisor = Self::new(product, SupervisorHooks::default());
                ExitCode::from(runtime.block_on(supervisor.supervise()).code)
            },
        )
    }

    pub fn new(product: SupervisedProduct, hooks: SupervisorHooks) -> Self {
        let lines = StatusLines::new(product.name, product.quiet);
        Self {
            product,
            lines,
            restarts: RestartPolicy::new(),
            port: None,
            ready: hooks.ready,
            external_stop: hooks.stop,
            keep_trying: hooks.keep_trying,
            ever_ready: false,
        }
    }

    pub async fn supervise(mut self) -> SupervisionEnd {
        let mut stop = match StopSignal::listen(self.external_stop.take()) {
            Ok(stop) => stop,
            Err(message) => return SupervisionEnd::ended(Self::report(&message)),
        };
        self.lines.running(
            &self.product.version,
            &self.product.checksum,
            &self.product.binary,
        );
        loop {
            let end = self.one_run(&mut stop).await;
            if let Some(code) = self.after(end, &mut stop).await {
                return code;
            }
        }
    }

    async fn after(&mut self, end: RunEnd, stop: &mut StopSignal) -> Option<SupervisionEnd> {
        match end {
            RunEnd::Stopped(stop_end) => Some(self.stopped(stop_end)),
            RunEnd::FailedStart(message) => Some(SupervisionEnd::ended(Self::report(&message))),
            RunEnd::Exited { exit, .. } if exit.stopped_by_user => {
                Some(SupervisionEnd::stopped(Self::QUIET_STOP_CODE))
            }
            RunEnd::Exited {
                exit,
                was_ready,
                ran_for,
            } => self.after_exit(exit, was_ready, ran_for, stop).await,
        }
    }

    async fn after_exit(
        &mut self,
        exit: ProductExit,
        was_ready: bool,
        ran_for: Duration,
        stop: &mut StopSignal,
    ) -> Option<SupervisionEnd> {
        self.ever_ready |= was_ready;
        if Self::ends_launcher(exit, self.ever_ready, self.product.restarts) {
            return Some(SupervisionEnd::ended(exit.code));
        }
        let delay = self.next_delay(ran_for);
        self.wait_or_stop(exit, delay, stop).await
    }

    fn next_delay(&mut self, ran_for: Duration) -> Option<Duration> {
        let delay = self
            .restarts
            .after_crash(std::time::Instant::now(), ran_for);
        if self.keep_trying {
            return delay.or(Some(RestartPolicy::LONGEST_DELAY));
        }
        delay
    }

    fn stopped(&self, end: StopEnd) -> SupervisionEnd {
        self.report_kill(end);
        SupervisionEnd::stopped(Self::stop_code(end))
    }

    fn report_kill(&self, end: StopEnd) {
        if end == StopEnd::KilledAfterWait {
            self.lines.killed(Self::STOP_WAIT);
        }
    }

    fn stop_code(end: StopEnd) -> u8 {
        if end == StopEnd::CutShort {
            return Self::FORCED_STOP_CODE;
        }
        Self::QUIET_STOP_CODE
    }

    fn ends_launcher(exit: ProductExit, ever_ready: bool, restarts: bool) -> bool {
        [exit.is_success(), !ever_ready, !restarts].contains(&true)
    }

    async fn wait_or_stop(
        &self,
        exit: ProductExit,
        delay: Option<Duration>,
        stop: &mut StopSignal,
    ) -> Option<SupervisionEnd> {
        let Some(delay) = delay else {
            self.lines.give_up(exit);
            return Some(SupervisionEnd::ended(exit.code));
        };
        self.lines.restart(exit, delay);
        tokio::select! {
            () = tokio::time::sleep(delay) => None,
            () = stop.received() => Some(SupervisionEnd::stopped(Self::QUIET_STOP_CODE)),
        }
    }

    async fn one_run(&mut self, stop: &mut StopSignal) -> RunEnd {
        let started = Instant::now();
        let token = match ControlToken::fresh() {
            Ok(token) => token,
            Err(message) => return RunEnd::FailedStart(message),
        };
        let arguments = self.arguments();
        let (child, sink) = match ProductProcess::spawn(&self.product.binary, &arguments) {
            Ok(spawned) => spawned,
            Err(message) => return RunEnd::FailedStart(message),
        };
        let process = match ProductProcess::start(child, sink, &token).await {
            Ok(Started::Running(process)) => *process,
            Ok(Started::ExitedEarly(exit)) => return Self::exited(exit, false, started),
            Err(message) => return RunEnd::FailedStart(message),
        };
        self.link(process, token, stop, started).await
    }

    async fn link(
        &mut self,
        mut process: ProductProcess,
        token: ControlToken,
        stop: &mut StopSignal,
        started: Instant,
    ) -> RunEnd {
        let (writer, reader) = match process.take_link() {
            Ok(pipes) => pipes,
            Err(message) => return Self::refused(&mut process, &message, started).await,
        };
        let deadline = StartDeadline::after(started, self.product.start_limit);
        let opened = tokio::select! {
            opened = ControlConnection::open(writer, reader, &token, deadline) => opened,
            exit = process.exited() => return Self::exited(exit, false, started),
            () = stop.received() => return RunEnd::Stopped(process.stop_on_request(Self::STOP_WAIT, stop.signalled()).await),
        };
        drop(token);
        match opened {
            Ok((connection, hello)) => {
                self.lines.hello(&hello);
                self.watch(&mut process, connection, stop, started).await
            }
            Err(message) => Self::refused(&mut process, &message, started).await,
        }
    }

    async fn refused(process: &mut ProductProcess, message: &str, started: Instant) -> RunEnd {
        let _ = Self::report(&format!("cannot open the control link: {message}"));
        let exit = process.stop_within(Self::STOP_WAIT).await;
        Self::exited(exit, false, started)
    }

    async fn watch(
        &mut self,
        process: &mut ProductProcess,
        mut connection: ControlConnection,
        stop: &mut StopSignal,
        started: Instant,
    ) -> RunEnd {
        let mut poll = StatusPoll::new();
        let mut ticker = tokio::time::interval(StatusPoll::INTERVAL);
        let mut was_ready = false;
        loop {
            let deadline = poll.deadline();
            tokio::select! {
                exit = process.exited() => return Self::exited(exit, was_ready, started),
                () = stop.received() => return RunEnd::Stopped(Self::stop_product(process, connection, stop).await),
                message = Self::next_message(&mut connection) => {
                    was_ready |= self.handle(message, &mut connection, &mut poll).await;
                }
                _ = ticker.tick() => Self::poll(&mut connection, &mut poll).await,
                () = Self::sleep_until(deadline) => {
                    poll.expire();
                    self.lines.silent();
                }
            }
        }
    }

    fn exited(exit: ProductExit, was_ready: bool, started: Instant) -> RunEnd {
        RunEnd::Exited {
            exit,
            was_ready,
            ran_for: started.elapsed(),
        }
    }

    async fn stop_product(
        process: &mut ProductProcess,
        mut connection: ControlConnection,
        stop: &mut StopSignal,
    ) -> StopEnd {
        let _ = connection
            .send(&LauncherMessage::Shutdown(LauncherShutdown::v1()))
            .await;
        drop(connection);
        process
            .stop_on_request(Self::STOP_WAIT, stop.signalled())
            .await
    }

    async fn next_message(connection: &mut ControlConnection) -> ControlMessage {
        if !connection.is_reading() {
            return std::future::pending().await;
        }
        connection.receive().await
    }

    async fn sleep_until(deadline: Option<Instant>) {
        match deadline {
            Some(deadline) => tokio::time::sleep_until(deadline).await,
            None => std::future::pending().await,
        }
    }

    async fn poll(connection: &mut ControlConnection, poll: &mut StatusPoll) {
        if connection.is_reading() {
            let request = LauncherMessage::Request(poll.request());
            let _ = connection.send(&request).await;
        }
    }

    async fn handle(
        &mut self,
        message: ControlMessage,
        connection: &mut ControlConnection,
        poll: &mut StatusPoll,
    ) -> bool {
        match message {
            ControlMessage::Message(message) => self.handle_message(message, poll),
            ControlMessage::Failure(failure) => {
                Self::answer_failure(connection, &failure.to_error()).await;
                false
            }
            ControlMessage::Broken(failure) => {
                Self::answer_failure(connection, &failure.to_error()).await;
                self.lines.broken(&failure);
                false
            }
            ControlMessage::Closed => {
                self.lines.closed();
                false
            }
        }
    }

    fn handle_message(&mut self, message: LauncherMessage, poll: &mut StatusPoll) -> bool {
        match message {
            LauncherMessage::Event(event) => self.handle_event(&event),
            LauncherMessage::Response(response) => {
                let answered = poll.answered(Some(&response.request_id));
                self.handle_status(answered, &response.output)
            }
            LauncherMessage::Error(error) => {
                let _ = poll.answered(error.request_id.as_deref());
                false
            }
            _ => false,
        }
    }

    fn handle_event(&mut self, event: &ProductEvent) -> bool {
        self.learn_port(event);
        self.lines.event(event);
        self.announce_ready(event);
        Self::is_ready(event.state)
    }

    fn announce_ready(&self, event: &ProductEvent) {
        let address = event.address.clone().unwrap_or_default();
        if let (Some(ready), true) = (&self.ready, Self::is_ready(event.state)) {
            ready.send_replace(Some(address));
        }
    }

    fn handle_status(&mut self, answered: bool, status: &yckr_contracts::ProductStatus) -> bool {
        if !answered {
            return false;
        }
        self.lines.status(status);
        Self::is_ready(status.state)
    }

    async fn answer_failure(
        connection: &mut ControlConnection,
        error: &yckr_contracts::LauncherError,
    ) {
        let _ = connection
            .send(&LauncherMessage::Error(error.clone()))
            .await;
    }

    fn is_ready(state: ProductState) -> bool {
        matches!(state, ProductState::Ready | ProductState::Serving)
    }

    fn learn_port(&mut self, event: &ProductEvent) {
        let port = event.address.as_deref().and_then(Self::port_of);
        if self.product.name == ProductName::KYCKR && port.is_some() {
            self.port = port;
        }
    }

    fn port_of(address: &str) -> Option<u16> {
        address.rsplit(':').next()?.parse().ok()
    }

    fn arguments(&self) -> Vec<String> {
        let mut arguments = self.product.arguments.clone();
        arguments.push(String::from(LauncherFlags::CONTROL));
        arguments.push(String::from(LauncherFlags::CONTROL_PIPES));
        arguments.extend(self.same_port());
        arguments
    }

    fn same_port(&self) -> Vec<String> {
        let given = self
            .product
            .arguments
            .iter()
            .any(|argument| argument == LauncherFlags::PORT);
        match (given, self.port) {
            (false, Some(port)) => vec![String::from(LauncherFlags::PORT), port.to_string()],
            _ => Vec::new(),
        }
    }

    fn fail(message: &str) -> ExitCode {
        ExitCode::from(Self::report(message))
    }

    fn report(message: &str) -> u8 {
        eprintln!("yckr: {message}");
        1
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use super::Supervisor;
    use crate::restart_policy::RestartPolicy;
    use crate::start_limit::StartLimit;
    use crate::stop_end::StopEnd;
    use crate::supervised_product::SupervisedProduct;
    use crate::supervisor_hooks::SupervisorHooks;

    const QUICK: Duration = Duration::from_millis(10);

    fn backend(keep_trying: bool) -> Supervisor {
        let product = SupervisedProduct {
            name: "kyckr",
            binary: PathBuf::from("kyckr"),
            arguments: Vec::new(),
            version: String::from("0.0.0-test"),
            checksum: String::new(),
            quiet: true,
            restarts: true,
            start_limit: StartLimit::default(),
        };
        let hooks = SupervisorHooks {
            keep_trying,
            ..SupervisorHooks::default()
        };
        Supervisor::new(product, hooks)
    }

    fn sixth_delay(supervisor: &mut Supervisor) -> Option<Duration> {
        for _ in 0..RestartPolicy::MAX_CRASHES {
            let _ = supervisor.next_delay(QUICK);
        }
        supervisor.next_delay(QUICK)
    }

    #[test]
    fn a_stop_that_ended_the_product_gives_0() {
        assert_eq!(Supervisor::stop_code(StopEnd::Ended), 0);
    }

    #[test]
    fn a_kill_after_the_wait_still_gives_0() {
        assert_eq!(Supervisor::stop_code(StopEnd::KilledAfterWait), 0);
    }

    #[test]
    fn a_second_stop_gives_130() {
        assert_eq!(Supervisor::stop_code(StopEnd::CutShort), 130);
    }

    #[test]
    fn a_backend_that_keeps_trying_waits_the_longest_delay_after_the_limit() {
        let mut supervisor = backend(true);
        assert_eq!(
            sixth_delay(&mut supervisor),
            Some(RestartPolicy::LONGEST_DELAY)
        );
    }

    #[test]
    fn a_backend_alone_gives_up_after_the_limit() {
        let mut supervisor = backend(false);
        assert_eq!(sixth_delay(&mut supervisor), None);
    }
}
