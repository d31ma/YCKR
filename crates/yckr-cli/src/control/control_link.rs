use super::control_channel::ControlChannel;
use super::control_source::ControlSource;
use super::control_token::ControlToken;
use super::control_transport::ControlTransport;
use super::stop_reason::StopReason;
use crate::CliFailure;
use crate::utils::ProductOutput;
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;
use yckr_contracts::{LauncherFlags, LauncherMessage};
use yckr_core::failure::Failure;

pub struct ControlLink {
    task: Option<JoinHandle<()>>,
}

impl ControlLink {
    const REFUSED: u16 = 1302;
    const FINISH_WAIT: Duration = Duration::from_secs(1);

    pub async fn start<S: ControlSource>(
        command: &str,
        control: Option<ControlTransport>,
        source: Arc<S>,
        stop: UnboundedSender<StopReason>,
    ) -> Result<Self, Failure> {
        Self::opened(command, control, source, stop).await
    }

    pub async fn finish(self) {
        Self::finished(self.task).await;
    }

    async fn opened<S: ControlSource>(
        command: &str,
        control: Option<ControlTransport>,
        source: Arc<S>,
        stop: UnboundedSender<StopReason>,
    ) -> Result<Self, Failure> {
        let Some(transport) = control else {
            return Ok(Self { task: None });
        };
        Self::linked(command, transport, source, stop).await
    }

    async fn linked<S: ControlSource>(
        command: &str,
        transport: ControlTransport,
        source: Arc<S>,
        stop: UnboundedSender<StopReason>,
    ) -> Result<Self, Failure> {
        Self::pipes_only(command, transport)?;
        ProductOutput::link();
        Self::connect(command, source, stop).await
    }

    async fn finished(task: Option<JoinHandle<()>>) {
        let Some(task) = task else {
            return;
        };
        let _finished = tokio::time::timeout(Self::FINISH_WAIT, task).await;
    }

    async fn connect<S: ControlSource>(
        command: &str,
        source: Arc<S>,
        stop: UnboundedSender<StopReason>,
    ) -> Result<Self, Failure> {
        let token = ControlToken::read(command)?;
        let channel = ControlChannel::standard().map_err(|error| Self::failure(command, &error))?;
        let (channel, first) = Self::answered(channel, source.as_ref(), token)
            .await
            .map_err(|error| Self::failure(command, &error))?;
        Self::require_ready(command, first)?;
        let task = tokio::spawn(channel.serve(source, stop));
        Ok(Self { task: Some(task) })
    }

    fn pipes_only(command: &str, transport: ControlTransport) -> Result<(), Failure> {
        match transport {
            ControlTransport::Pipes => Ok(()),
            ControlTransport::Other(value) => Err(Self::not_pipes(command, &value)),
        }
    }

    async fn answered<S: ControlSource>(
        mut channel: ControlChannel,
        source: &S,
        token: String,
    ) -> io::Result<(ControlChannel, LauncherMessage)> {
        channel.hello(source, token)?;
        let first = channel.first_message().await?;
        Ok((channel, first))
    }

    fn require_ready(command: &str, first: LauncherMessage) -> Result<(), Failure> {
        match first {
            LauncherMessage::Ready(_ready) => Ok(()),
            LauncherMessage::Error(error) => {
                Err(Self::failure(command, &io::Error::other(error.message)))
            }
            _other => Err(Self::failure(
                command,
                &io::Error::other("the launcher did not answer hello with ready"),
            )),
        }
    }

    fn not_pipes(command: &str, value: &str) -> Failure {
        CliFailure::create(
            Self::REFUSED,
            format!(
                "{command} --control takes only {}; {value} is not supported.",
                LauncherFlags::CONTROL_PIPES
            ),
            Self::help(command),
        )
    }

    fn failure(command: &str, error: &io::Error) -> Failure {
        CliFailure::create(
            Self::REFUSED,
            format!("The control connection to the launcher failed: {error}"),
            Self::help(command),
        )
    }

    fn help(command: &str) -> String {
        format!(
            "Start {command} through yckr, which links to it over standard input and standard output."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::ControlLink;
    use crate::control::control_channel::ControlChannel;
    use crate::control::control_transport::ControlTransport;
    use crate::control::input_line::InputLine;
    use crate::control::link_writer::LinkWriter;
    use crate::control::test_source::TestSource;
    use std::time::Duration;
    use tokio::sync::mpsc::unbounded_channel;
    use yckr_contracts::{
        LauncherError, LauncherErrorCode, LauncherIdentity, LauncherLine, LauncherMessage,
        LauncherName, LauncherReady, LauncherShutdown,
    };

    const COMMAND: &str = "kyckr serve";
    const TOKEN: &str = "fixture_token_not_a_secret_0000000000000000";

    fn refusal(transport: ControlTransport) -> Option<String> {
        ControlLink::pipes_only(COMMAND, transport)
            .err()
            .map(|failure| format!("{failure:?}"))
    }

    fn ready_failure(first: LauncherMessage) -> Option<String> {
        ControlLink::require_ready(COMMAND, first)
            .err()
            .map(|failure| format!("{failure:?}"))
    }

    fn ready_message() -> LauncherMessage {
        LauncherMessage::Ready(LauncherReady {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            launcher: LauncherIdentity {
                name: LauncherName::Yckr,
                version: String::from("1.0.0"),
            },
        })
    }

    #[test]
    fn the_pipes_transport_is_accepted() {
        assert_eq!(refusal(ControlTransport::Pipes), None);
    }

    #[test]
    fn an_address_given_to_control_is_refused_with_the_pipes_value_named() {
        let refused =
            refusal(ControlTransport::Other(String::from("127.0.0.1:4000"))).unwrap_or_default();
        assert!(refused.contains("--control takes only stdio"), "{refused}");
        assert!(refused.contains("127.0.0.1:4000"), "{refused}");
    }

    #[test]
    fn a_ready_answer_opens_the_link() {
        assert_eq!(ready_failure(ready_message()), None);
    }

    #[test]
    fn an_error_answer_fails_the_start_with_its_message() {
        let refused = ready_failure(LauncherMessage::Error(LauncherError::new(
            LauncherLine::PROTOCOL_VERSION,
            None,
            LauncherErrorCode::BadToken,
            "the control token does not match",
        )))
        .unwrap_or_default();
        assert!(
            refused.contains("the control token does not match"),
            "{refused}"
        );
    }

    #[test]
    fn another_first_message_fails_the_start() {
        let refused = ready_failure(LauncherMessage::Shutdown(LauncherShutdown {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            grace_ms: 0,
        }))
        .unwrap_or_default();
        assert!(
            refused.contains("did not answer hello with ready"),
            "{refused}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_ready_that_comes_after_ten_minutes_still_opens_the_link() -> Result<(), String> {
        let (input, receiver) = unbounded_channel();
        let (output, _written) = LinkWriter::capture();
        let channel = ControlChannel::new(receiver, output);
        let ready = LauncherLine::encode(&ready_message()).map_err(|failure| failure.message)?;
        let source = TestSource::new();
        let answered = ControlLink::answered(channel, &source, String::from(TOKEN));
        let late = async {
            tokio::time::sleep(Duration::from_mins(10)).await;
            input.send(InputLine::Text(ready))
        };
        let (answered, sent) = tokio::join!(answered, late);
        let message = answered
            .map(|(_channel, first)| first)
            .map_err(|error| error.to_string());
        assert_eq!(message, Ok(ready_message()));
        assert_eq!(sent, Ok(()));
        Ok(())
    }

    #[tokio::test]
    async fn the_launcher_ends_the_wait_when_it_closes_standard_input() {
        let (input, receiver) = unbounded_channel::<InputLine>();
        let (output, _written) = LinkWriter::capture();
        let channel = ControlChannel::new(receiver, output);
        drop(input);
        let answered =
            ControlLink::answered(channel, &TestSource::new(), String::from(TOKEN)).await;
        let message = answered
            .map(|_answered| ())
            .map_err(|error| error.to_string());
        assert_eq!(
            message,
            Err(String::from(
                "the launcher closed standard input before ready"
            ))
        );
    }
}
