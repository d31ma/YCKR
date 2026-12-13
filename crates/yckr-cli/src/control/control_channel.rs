use super::control_source::ControlSource;
use super::input_line::InputLine;
use super::link_step::LinkStep;
use super::link_writer::LinkWriter;
use super::stdin_lines::StdinLines;
use super::stop_reason::StopReason;
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::sync::watch::Receiver;
use yckr_contracts::{
    LauncherError, LauncherErrorCode, LauncherLine, LauncherLineFailure, LauncherMessage,
    LauncherRequest, LauncherResponse, LauncherShutdown, ProductHello, ProductState,
};

pub(crate) struct ControlChannel {
    input: UnboundedReceiver<InputLine>,
    input_open: bool,
    output: LinkWriter,
}

impl ControlChannel {
    const VERSION: u16 = LauncherLine::PROTOCOL_VERSION;
    const UNEXPECTED: &'static str = "a product expects only request and shutdown after ready";
    const UNKNOWN_OPERATION: &'static str = "status is the only operation in v1";
    const TOO_LONG: &'static str = "a line is at most 65536 bytes";
    const INPUT_ENDED: &'static str = "the launcher closed standard input before ready";
    const INPUT_TOO_LONG: &'static str = "the launcher's first line is longer than 65536 bytes";

    pub(crate) fn standard() -> io::Result<Self> {
        Ok(Self::new(
            StdinLines::spawn(),
            LinkWriter::standard_output()?,
        ))
    }

    pub(crate) fn new(input: UnboundedReceiver<InputLine>, output: LinkWriter) -> Self {
        Self {
            input,
            input_open: true,
            output,
        }
    }

    pub(crate) fn hello<S: ControlSource>(&mut self, source: &S, token: String) -> io::Result<()> {
        let hello = ProductHello {
            protocol_version: Self::VERSION,
            supported_versions: LauncherLine::SUPPORTED_VERSIONS.to_vec(),
            product: source.identity(),
            pid: std::process::id(),
            token,
        };
        self.send(&LauncherMessage::Hello(hello))
    }

    pub(crate) async fn first_message(&mut self) -> io::Result<LauncherMessage> {
        let received = self.input.recv().await;
        Self::first(received.unwrap_or(InputLine::Ended))
    }

    pub(crate) async fn serve<S: ControlSource>(
        self,
        source: Arc<S>,
        stop: UnboundedSender<StopReason>,
    ) {
        self.serve_until_closed(source.as_ref(), &stop).await;
    }

    fn first(line: InputLine) -> io::Result<LauncherMessage> {
        match line {
            InputLine::Text(text) => {
                LauncherLine::decode(&text).map_err(|failure| io::Error::other(failure.message))
            }
            InputLine::TooLong => Err(io::Error::other(Self::INPUT_TOO_LONG)),
            InputLine::Ended => Err(io::Error::other(Self::INPUT_ENDED)),
        }
    }

    async fn serve_until_closed<S: ControlSource>(
        mut self,
        source: &S,
        stop: &UnboundedSender<StopReason>,
    ) {
        let mut changes = source.changes();
        let current = changes.borrow_and_update().clone();
        let mut open = self.report(&current, source);
        while open {
            open = self.next_step(&mut changes, source, stop).await;
        }
    }

    async fn next_step<S: ControlSource>(
        &mut self,
        changes: &mut Receiver<S::View>,
        source: &S,
        stop: &UnboundedSender<StopReason>,
    ) -> bool {
        tokio::select! {
            received = self.input.recv(), if self.input_open => self.answer(received.unwrap_or(InputLine::Ended), source, stop),
            update = changes.changed() => self.changed(update.is_ok(), changes, source),
        }
    }

    fn changed<S: ControlSource>(
        &mut self,
        alive: bool,
        changes: &mut Receiver<S::View>,
        source: &S,
    ) -> bool {
        if !alive {
            return false;
        }
        let view = changes.borrow_and_update().clone();
        self.report(&view, source)
    }

    fn report<S: ControlSource>(&mut self, view: &S::View, source: &S) -> bool {
        let event = source.event(view);
        let open = !matches!(event.state, ProductState::Stopping | ProductState::Failed);
        let sent = self.send(&LauncherMessage::Event(event));
        [sent.is_ok(), open] == [true, true]
    }

    fn answer<S: ControlSource>(
        &mut self,
        received: InputLine,
        source: &S,
        stop: &UnboundedSender<StopReason>,
    ) -> bool {
        let next = Self::reply_to(received, source, stop);
        self.take(next)
    }

    fn take(&mut self, step: LinkStep) -> bool {
        match step {
            LinkStep::Reply(message) => self.send(&message).is_ok(),
            LinkStep::Stopping => self.stopping(),
            LinkStep::InputClosed => self.close_input(),
        }
    }

    fn reply_to<S: ControlSource>(
        received: InputLine,
        source: &S,
        stop: &UnboundedSender<StopReason>,
    ) -> LinkStep {
        match received {
            InputLine::Text(text) => Self::decoded(&text, source, stop),
            InputLine::TooLong => LinkStep::Reply(Self::too_long()),
            InputLine::Ended => Self::input_ended(stop),
        }
    }

    fn close_input(&mut self) -> bool {
        self.input_open = false;
        self.stopping()
    }

    fn stopping(&self) -> bool {
        self.output.stopping();
        true
    }

    fn decoded<S: ControlSource>(
        text: &str,
        source: &S,
        stop: &UnboundedSender<StopReason>,
    ) -> LinkStep {
        Self::step(LauncherLine::decode(text), source, stop)
    }

    fn step<S: ControlSource>(
        decoded: Result<LauncherMessage, LauncherLineFailure>,
        source: &S,
        stop: &UnboundedSender<StopReason>,
    ) -> LinkStep {
        match decoded {
            Ok(LauncherMessage::Shutdown(shutdown)) => Self::shut_down(&shutdown, stop),
            other => LinkStep::Reply(Self::reply(other, source)),
        }
    }

    fn shut_down(shutdown: &LauncherShutdown, stop: &UnboundedSender<StopReason>) -> LinkStep {
        let grace = Duration::from_millis(u64::from(shutdown.grace_ms));
        let _sent = stop.send(StopReason::Shutdown(grace));
        LinkStep::Stopping
    }

    fn input_ended(stop: &UnboundedSender<StopReason>) -> LinkStep {
        let _sent = stop.send(StopReason::InputEnded);
        LinkStep::InputClosed
    }

    fn reply<S: ControlSource>(
        decoded: Result<LauncherMessage, LauncherLineFailure>,
        source: &S,
    ) -> LauncherMessage {
        match decoded {
            Ok(LauncherMessage::Request(request)) => Self::request_answer(request, source),
            Ok(_other) => Self::error(None, LauncherErrorCode::MalformedMessage, Self::UNEXPECTED),
            Err(failure) => LauncherMessage::Error(failure.to_error()),
        }
    }

    fn request_answer<S: ControlSource>(request: LauncherRequest, source: &S) -> LauncherMessage {
        if request.operation != LauncherRequest::STATUS {
            return Self::error(
                Some(request.request_id),
                LauncherErrorCode::UnknownOperation,
                Self::UNKNOWN_OPERATION,
            );
        }
        LauncherMessage::Response(LauncherResponse {
            protocol_version: Self::VERSION,
            request_id: request.request_id,
            output: source.status(),
        })
    }

    fn too_long() -> LauncherMessage {
        Self::error(None, LauncherErrorCode::MessageTooLarge, Self::TOO_LONG)
    }

    fn error(request_id: Option<String>, code: LauncherErrorCode, text: &str) -> LauncherMessage {
        LauncherMessage::Error(LauncherError::new(Self::VERSION, request_id, code, text))
    }

    fn send(&mut self, message: &LauncherMessage) -> io::Result<()> {
        let line =
            LauncherLine::encode(message).map_err(|failure| io::Error::other(failure.message))?;
        self.output.send(line)
    }
}

#[cfg(test)]
mod tests {
    use super::ControlChannel;
    use crate::control::input_line::InputLine;
    use crate::control::link_step::LinkStep;
    use crate::control::link_writer::LinkWriter;
    use crate::control::stop_reason::StopReason;
    use crate::control::test_source::TestSource;
    use std::sync::mpsc::Receiver;
    use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
    use yckr_contracts::{
        LauncherErrorCode, LauncherIdentity, LauncherLine, LauncherMessage, LauncherName,
        LauncherReady, LauncherRequest, ProductName, ProductState,
    };

    const TOKEN: &str = "fixture_token_not_a_secret_0000000000000000";

    fn channel() -> (ControlChannel, UnboundedSender<InputLine>, Receiver<String>) {
        let (input, receiver) = unbounded_channel();
        let (output, written) = LinkWriter::capture();
        (ControlChannel::new(receiver, output), input, written)
    }

    fn decoded(line: &str) -> LauncherMessage {
        LauncherLine::decode(line).unwrap_or_else(|failure| panic!("{}", failure.message))
    }

    fn encoded(message: &LauncherMessage) -> String {
        LauncherLine::encode(message).unwrap_or_else(|failure| panic!("{}", failure.message))
    }

    fn ready() -> LauncherMessage {
        LauncherMessage::Ready(LauncherReady {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            launcher: LauncherIdentity {
                name: LauncherName::Yckr,
                version: String::from("1.0.0"),
            },
        })
    }

    fn request(operation: &str) -> String {
        let mut request = LauncherRequest::status(LauncherLine::PROTOCOL_VERSION, "status_0001");
        operation.clone_into(&mut request.operation);
        encoded(&LauncherMessage::Request(request))
    }

    fn reply(line: InputLine) -> (LinkStep, Vec<StopReason>) {
        let (stop, mut asked) = unbounded_channel();
        let reply = ControlChannel::reply_to(line, &TestSource::new(), &stop);
        drop(stop);
        let mut stops = Vec::new();
        while let Ok(grace) = asked.try_recv() {
            stops.push(grace);
        }
        (reply, stops)
    }

    #[test]
    fn the_hello_is_the_first_line_and_carries_the_token() {
        let (mut channel, _input, written) = channel();
        channel
            .hello(&TestSource::new(), String::from(TOKEN))
            .unwrap_or_else(|error| panic!("{error}"));
        let first = written.try_recv().unwrap_or_default();
        let LauncherMessage::Hello(hello) = decoded(&first) else {
            panic!("the first line is not hello: {first}");
        };
        assert_eq!(hello.token, TOKEN);
        assert_eq!(hello.product.name, ProductName::Kyckr);
        assert_eq!(hello.supported_versions, vec![1]);
    }

    #[tokio::test]
    async fn the_first_message_is_the_launcher_s_first_line() {
        let (mut channel, input, _written) = channel();
        input
            .send(InputLine::Text(encoded(&ready())))
            .unwrap_or_else(|_| unreachable!());
        let first = channel.first_message().await;
        assert!(matches!(first, Ok(LauncherMessage::Ready(_))), "{first:?}");
    }

    #[tokio::test]
    async fn the_end_of_input_before_ready_is_an_error() {
        let (mut channel, input, _written) = channel();
        input
            .send(InputLine::Ended)
            .unwrap_or_else(|_| unreachable!());
        let first = channel.first_message().await;
        let message = first.map(|_message| ()).map_err(|error| error.to_string());
        assert_eq!(
            message,
            Err(String::from(
                "the launcher closed standard input before ready"
            ))
        );
    }

    #[test]
    fn a_status_request_gets_a_response_with_its_request_id() {
        let (reply, stops) = reply(InputLine::Text(request(LauncherRequest::STATUS)));
        let LinkStep::Reply(LauncherMessage::Response(response)) = reply else {
            panic!("status got no response: {reply:?}");
        };
        assert_eq!(response.request_id, "status_0001");
        assert_eq!(response.output.state, ProductState::Ready);
        assert!(stops.is_empty());
    }

    #[test]
    fn another_operation_gets_unknown_operation() {
        let (reply, _stops) = reply(InputLine::Text(request("restart")));
        let LinkStep::Reply(LauncherMessage::Error(error)) = reply else {
            panic!("restart got no error: {reply:?}");
        };
        assert_eq!(error.code, LauncherErrorCode::UnknownOperation);
        assert_eq!(error.request_id.as_deref(), Some("status_0001"));
    }

    #[test]
    fn a_line_over_the_limit_gets_message_too_large_and_the_link_stays_open() {
        let (reply, stops) = reply(InputLine::TooLong);
        let LinkStep::Reply(LauncherMessage::Error(error)) = reply else {
            panic!("a long line got no error: {reply:?}");
        };
        assert_eq!(error.code, LauncherErrorCode::MessageTooLarge);
        assert!(stops.is_empty());
    }

    #[test]
    fn the_end_of_input_closes_the_input_side_and_asks_for_a_stop() {
        let (reply, stops) = reply(InputLine::Ended);
        assert!(matches!(reply, LinkStep::InputClosed), "{reply:?}");
        assert_eq!(stops, vec![StopReason::InputEnded]);
    }

    #[test]
    fn a_shutdown_asks_for_a_stop_with_its_grace_and_marks_the_link_as_stopping() {
        let shutdown = LauncherMessage::Shutdown(yckr_contracts::LauncherShutdown {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            grace_ms: 2_500,
        });
        let (reply, stops) = reply(InputLine::Text(encoded(&shutdown)));
        assert!(matches!(reply, LinkStep::Stopping), "{reply:?}");
        assert_eq!(
            stops,
            vec![StopReason::Shutdown(std::time::Duration::from_millis(
                2_500
            ))]
        );
    }
}
