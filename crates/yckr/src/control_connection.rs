use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};

use yckr_contracts::{
    ControlTokenForm, LauncherError, LauncherErrorCode, LauncherIdentity, LauncherLine,
    LauncherLineFailure, LauncherMessage, LauncherName, LauncherReady, ProductHello,
};

use crate::control_message::ControlMessage;
use crate::control_token::ControlToken;
use crate::product_process::{LinkSink, LinkSource};
use crate::start_deadline::StartDeadline;

pub struct ControlConnection {
    reader: Option<BufReader<LinkSource>>,
    writer: LinkSink,
    pending: Vec<u8>,
}

enum HelloCheck {
    Accepted(ProductHello),
    Refused(LauncherError),
}

impl ControlConnection {
    const LAUNCHER_VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const READ_LIMIT: usize = LauncherLine::MAX_LINE_BYTES + 2;
    const LINE_END: [u8; 2] = *b"\n\r";

    pub async fn open(
        writer: LinkSink,
        reader: LinkSource,
        token: &ControlToken,
        deadline: StartDeadline,
    ) -> Result<(Self, ProductHello), String> {
        let mut connection = Self {
            reader: Some(BufReader::new(reader)),
            writer,
            pending: Vec::new(),
        };
        let line = tokio::time::timeout_at(deadline.until, connection.read_line())
            .await
            .map_err(|_| deadline.limit.no_hello())?;
        let check = Self::check(line.as_deref(), token);
        connection.answer(check).await
    }

    pub async fn send(&mut self, message: &LauncherMessage) -> Result<(), String> {
        let line = LauncherLine::encode(message).map_err(|failure| failure.message)?;
        self.writer
            .write_all(format!("{line}\n").as_bytes())
            .await
            .map_err(Self::write_failed)?;
        self.writer.flush().await.map_err(Self::write_failed)
    }

    pub async fn receive(&mut self) -> ControlMessage {
        let bytes = self.read_line().await;
        let message = Self::message_of(bytes.as_deref());
        self.stop_reading_after(&message);
        message
    }

    pub fn is_reading(&self) -> bool {
        self.reader.is_some()
    }

    async fn answer(self, check: HelloCheck) -> Result<(Self, ProductHello), String> {
        match check {
            HelloCheck::Accepted(hello) => self.welcome(hello).await,
            HelloCheck::Refused(error) => self.refuse(error).await,
        }
    }

    async fn welcome(mut self, hello: ProductHello) -> Result<(Self, ProductHello), String> {
        let ready = LauncherMessage::Ready(LauncherReady {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            launcher: LauncherIdentity {
                name: LauncherName::Yckr,
                version: String::from(Self::LAUNCHER_VERSION),
            },
        });
        self.send(&ready).await?;
        Ok((self, hello))
    }

    async fn refuse(mut self, error: LauncherError) -> Result<(Self, ProductHello), String> {
        let message = error.message.clone();
        let _ = self.send(&LauncherMessage::Error(error)).await;
        Err(message)
    }

    fn check(line: Option<&[u8]>, token: &ControlToken) -> HelloCheck {
        let decoded = line.map(|bytes| LauncherLine::decode(&Self::text_of(bytes)));
        match decoded {
            Some(Ok(LauncherMessage::Hello(hello))) => Self::check_hello(hello, token),
            Some(Ok(_)) => HelloCheck::Refused(Self::error(
                LauncherErrorCode::NotReady,
                "the first line on the control link must be hello",
            )),
            Some(Err(failure)) => HelloCheck::Refused(failure.to_error()),
            None => HelloCheck::Refused(Self::error(
                LauncherErrorCode::NotReady,
                "the control link closed before hello",
            )),
        }
    }

    fn check_hello(hello: ProductHello, token: &ControlToken) -> HelloCheck {
        if !Self::token_fits(&hello, token) {
            return HelloCheck::Refused(Self::error(
                LauncherErrorCode::BadToken,
                "the control token does not match",
            ));
        }
        Self::check_version(hello)
    }

    fn check_version(hello: ProductHello) -> HelloCheck {
        if hello
            .supported_versions
            .contains(&LauncherLine::PROTOCOL_VERSION)
        {
            return HelloCheck::Accepted(hello);
        }
        HelloCheck::Refused(Self::unsupported(&hello))
    }

    fn token_fits(hello: &ProductHello, token: &ControlToken) -> bool {
        ControlTokenForm::matches(&hello.token) && token.matches(&hello.token)
    }

    fn unsupported(hello: &ProductHello) -> LauncherError {
        let versions: Vec<String> = hello
            .supported_versions
            .iter()
            .map(u16::to_string)
            .collect();
        let mut error = Self::error(
            LauncherErrorCode::UnsupportedProtocolVersion,
            &format!(
                "this launcher speaks protocol {}; the product speaks {}",
                LauncherLine::PROTOCOL_VERSION,
                versions.join(", ")
            ),
        );
        error.details =
            serde_json::json!({ "supported_versions": LauncherLine::SUPPORTED_VERSIONS })
                .as_object()
                .cloned();
        error
    }

    fn error(code: LauncherErrorCode, message: &str) -> LauncherError {
        LauncherError::new(LauncherLine::PROTOCOL_VERSION, None, code, message)
    }

    fn write_failed(error: std::io::Error) -> String {
        format!("the control link failed: {error}")
    }

    fn message_of(bytes: Option<&[u8]>) -> ControlMessage {
        match bytes.map(Self::content_of) {
            None => ControlMessage::Closed,
            Some(content) if content.len() > LauncherLine::MAX_LINE_BYTES => {
                ControlMessage::Broken(Self::too_long())
            }
            Some(content) => LauncherLine::decode(&String::from_utf8_lossy(content))
                .map_or_else(ControlMessage::Failure, ControlMessage::Message),
        }
    }

    fn stop_reading_after(&mut self, message: &ControlMessage) {
        if matches!(message, ControlMessage::Closed | ControlMessage::Broken(_)) {
            self.reader = None;
        }
    }

    fn too_long() -> LauncherLineFailure {
        LauncherLineFailure::new(
            LauncherErrorCode::MessageTooLarge,
            None,
            format!(
                "a line is longer than {} bytes; the control link is closed",
                LauncherLine::MAX_LINE_BYTES
            ),
        )
    }

    async fn read_line(&mut self) -> Option<Vec<u8>> {
        let reader = self.reader.as_mut()?;
        let room = Self::READ_LIMIT.saturating_sub(self.pending.len());
        let limit = u64::try_from(room).unwrap_or(u64::MAX);
        let read = reader
            .take(limit)
            .read_until(b'\n', &mut self.pending)
            .await
            .ok()?;
        Self::finished_line(read, &mut self.pending)
    }

    fn finished_line(read: usize, pending: &mut Vec<u8>) -> Option<Vec<u8>> {
        if read == 0 && pending.is_empty() {
            return None;
        }
        Some(std::mem::take(pending))
    }

    fn text_of(bytes: &[u8]) -> String {
        String::from_utf8_lossy(Self::content_of(bytes)).into_owned()
    }

    fn content_of(bytes: &[u8]) -> &[u8] {
        let end = bytes
            .iter()
            .rposition(|byte| !Self::LINE_END.contains(byte))
            .map_or(0, |index| index + 1);
        &bytes[..end]
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::{Value, json};
    use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, DuplexStream};
    use tokio::time::Instant;
    use yckr_contracts::{LauncherLine, LauncherMessage};

    use super::ControlConnection;
    use crate::control_message::ControlMessage;
    use crate::control_token::ControlToken;
    use crate::start_deadline::StartDeadline;
    use crate::start_limit::StartLimit;

    struct FakeProduct {
        input: BufReader<DuplexStream>,
        output: DuplexStream,
        token: ControlToken,
    }

    impl FakeProduct {
        const PIPE_BYTES: usize = 256 * 1024;
        const PIECE_BYTES: usize = 4_096;
        const GENEROUS_LIMIT: Duration = Duration::from_mins(2);
        const WRONG_TOKEN: &'static str = "fixture_token_that_is_wrong_000000000000000";

        fn start() -> (Self, DuplexStream, DuplexStream) {
            let (launcher_writer, product_input) = tokio::io::duplex(Self::PIPE_BYTES);
            let (product_output, launcher_reader) = tokio::io::duplex(Self::PIPE_BYTES);
            let product = Self {
                input: BufReader::new(product_input),
                output: product_output,
                token: ControlToken::fresh().expect("token"),
            };
            (product, launcher_writer, launcher_reader)
        }

        fn hello(token: &str, versions: &[u16]) -> Value {
            json!({
                "protocol_version": 1, "kind": "hello", "supported_versions": versions,
                "product": { "name": "kwyckr", "version": "0.0.0-test", "commit": "abc1234" },
                "pid": 1, "token": token
            })
        }

        fn own_token(&self) -> String {
            self.token.stdin_line().trim_end().to_owned()
        }

        async fn say(&mut self, text: &str) {
            self.output
                .write_all(text.as_bytes())
                .await
                .expect("write to the launcher");
        }

        async fn say_line(&mut self, value: &Value) {
            self.say(&format!("{value}\n")).await;
        }

        async fn heard(&mut self) -> String {
            let mut line = String::new();
            let _ = self.input.read_line(&mut line).await;
            line
        }

        async fn open(
            &self,
            writer: DuplexStream,
            reader: DuplexStream,
            within: Duration,
        ) -> Result<ControlConnection, String> {
            let deadline = Self::deadline(within);
            ControlConnection::open(Box::new(writer), Box::new(reader), &self.token, deadline)
                .await
                .map(|(connection, _)| connection)
        }

        fn deadline(within: Duration) -> StartDeadline {
            StartDeadline {
                until: Instant::now() + within,
                limit: StartLimit::default(),
            }
        }
    }

    #[tokio::test]
    async fn a_hello_with_the_right_token_gets_ready() {
        let (mut product, writer, reader) = FakeProduct::start();
        let token = product.own_token();
        product.say_line(&FakeProduct::hello(&token, &[1])).await;
        let opened = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await;
        assert!(opened.is_ok());
        assert!(product.heard().await.contains("\"kind\":\"ready\""));
    }

    #[tokio::test]
    async fn a_wrong_token_gets_bad_token_and_the_input_is_closed() {
        let (mut product, writer, reader) = FakeProduct::start();
        let hello = FakeProduct::hello(FakeProduct::WRONG_TOKEN, &[1]);
        product.say_line(&hello).await;
        let opened = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await;
        assert_eq!(
            opened.err().as_deref(),
            Some("the control token does not match")
        );
        assert!(product.heard().await.contains("\"code\":\"bad_token\""));
        assert_eq!(product.heard().await, "");
    }

    #[tokio::test]
    async fn a_first_line_that_is_not_hello_is_refused() {
        let (mut product, writer, reader) = FakeProduct::start();
        product
            .say_line(&json!({ "protocol_version": 1, "kind": "event", "state": "starting" }))
            .await;
        let opened = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await;
        let message = opened.err().unwrap_or_default();
        assert!(message.contains("must be hello"), "{message}");
    }

    #[tokio::test]
    async fn plain_text_before_hello_is_refused() {
        let (mut product, writer, reader) = FakeProduct::start();
        product.say("listening on port 3000\n").await;
        let opened = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await;
        assert!(opened.is_err());
        assert!(
            product
                .heard()
                .await
                .contains("\"code\":\"malformed_message\"")
        );
    }

    #[tokio::test]
    async fn an_output_closed_before_hello_is_refused() {
        let (product, writer, reader) = FakeProduct::start();
        let FakeProduct { output, token, .. } = product;
        drop(output);
        let deadline = FakeProduct::deadline(FakeProduct::GENEROUS_LIMIT);
        let opened =
            ControlConnection::open(Box::new(writer), Box::new(reader), &token, deadline).await;
        assert_eq!(
            opened.err().as_deref(),
            Some("the control link closed before hello")
        );
    }

    #[tokio::test]
    async fn no_hello_before_the_deadline_is_refused() {
        let (product, writer, reader) = FakeProduct::start();
        let opened = product
            .open(writer, reader, Duration::from_millis(50))
            .await;
        let message = opened.err().unwrap_or_default();
        assert!(message.contains("did not say hello"), "{message}");
    }

    #[tokio::test]
    async fn an_unsupported_protocol_version_is_refused_with_the_supported_versions() {
        let (mut product, writer, reader) = FakeProduct::start();
        let token = product.own_token();
        product.say_line(&FakeProduct::hello(&token, &[2])).await;
        let opened = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await;
        assert_eq!(
            opened.err().as_deref(),
            Some("this launcher speaks protocol 1; the product speaks 2")
        );
        let answer = product.heard().await;
        assert!(answer.contains("\"supported_versions\":[1]"), "{answer}");
    }

    #[tokio::test]
    async fn a_line_over_the_limit_ends_the_link() {
        let (mut product, writer, reader) = FakeProduct::start();
        let token = product.own_token();
        product.say_line(&FakeProduct::hello(&token, &[1])).await;
        let mut connection = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await
            .expect("the link opens");
        let long = "x".repeat(LauncherLine::MAX_LINE_BYTES + 1);
        product.say(&format!("{long}\n")).await;
        assert!(matches!(
            connection.receive().await,
            ControlMessage::Broken(_)
        ));
        assert!(!connection.is_reading());
        assert!(matches!(connection.receive().await, ControlMessage::Closed));
    }

    #[tokio::test]
    async fn a_line_of_exactly_the_limit_with_crlf_is_read_whole() {
        let (mut product, writer, reader) = FakeProduct::start();
        let token = product.own_token();
        product.say_line(&FakeProduct::hello(&token, &[1])).await;
        let mut connection = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await
            .expect("the link opens");
        let exact = "x".repeat(LauncherLine::MAX_LINE_BYTES);
        product.say(&format!("{exact}\r\n")).await;
        assert!(matches!(
            connection.receive().await,
            ControlMessage::Failure(_)
        ));
        assert!(connection.is_reading());
    }

    #[tokio::test]
    async fn carriage_returns_before_the_newline_are_accepted() {
        let (mut product, writer, reader) = FakeProduct::start();
        let token = product.own_token();
        let hello = FakeProduct::hello(&token, &[1]);
        product.say(&format!("{hello}\r\n")).await;
        let mut connection = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await
            .expect("the link opens");
        let event = json!({ "protocol_version": 1, "kind": "event", "state": "ready" });
        product.say(&format!("{event}\r\n")).await;
        assert!(matches!(
            connection.receive().await,
            ControlMessage::Message(LauncherMessage::Event(_))
        ));
    }

    #[tokio::test]
    async fn a_receive_cancelled_in_the_middle_of_a_line_keeps_what_it_read() {
        let (mut product, writer, reader) = FakeProduct::start();
        let token = product.own_token();
        product.say_line(&FakeProduct::hello(&token, &[1])).await;
        let mut connection = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await
            .expect("the link opens");
        let event = json!({ "protocol_version": 1, "kind": "event", "state": "ready" }).to_string();
        let (first, second) = event.split_at(event.len() / 2);
        product.say(first).await;
        let cancelled = tokio::time::timeout(Duration::from_millis(50), connection.receive()).await;
        assert!(cancelled.is_err(), "the half line must not end a receive");
        product.say(&format!("{second}\n")).await;
        assert!(matches!(
            connection.receive().await,
            ControlMessage::Message(LauncherMessage::Event(_))
        ));
    }

    #[tokio::test]
    async fn a_long_line_that_arrives_in_pieces_still_ends_the_link() {
        let (mut product, writer, reader) = FakeProduct::start();
        let token = product.own_token();
        product.say_line(&FakeProduct::hello(&token, &[1])).await;
        let mut connection = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await
            .expect("the link opens");
        let piece = "x".repeat(FakeProduct::PIECE_BYTES);
        let pieces = LauncherLine::MAX_LINE_BYTES / FakeProduct::PIECE_BYTES;
        for _ in 0..pieces {
            product.say(&piece).await;
            let cancelled =
                tokio::time::timeout(Duration::from_millis(5), connection.receive()).await;
            assert!(cancelled.is_err(), "a piece must not end a receive");
        }
        product.say("x\n").await;
        assert!(matches!(
            connection.receive().await,
            ControlMessage::Broken(_)
        ));
    }

    #[tokio::test]
    async fn the_end_of_the_output_closes_the_link() {
        let (mut product, writer, reader) = FakeProduct::start();
        let token = product.own_token();
        product.say_line(&FakeProduct::hello(&token, &[1])).await;
        let mut connection = product
            .open(writer, reader, FakeProduct::GENEROUS_LIMIT)
            .await
            .expect("the link opens");
        drop(product);
        assert!(matches!(connection.receive().await, ControlMessage::Closed));
        assert!(!connection.is_reading());
    }
}
