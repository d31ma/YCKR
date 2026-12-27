use std::future::Future;
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt as _};
use tokio::process::{Child, Command};

use crate::control_token::ControlToken;
use crate::product_exit::ProductExit;
use crate::started::Started;
use crate::stop_end::StopEnd;

pub type LinkSink = Box<dyn AsyncWrite + Unpin + Send>;
pub type LinkSource = Box<dyn AsyncRead + Unpin + Send>;

pub struct ProductProcess {
    child: Child,
    stdin: Option<LinkSink>,
}

impl ProductProcess {
    pub const TOKEN_REFUSED_WAIT: Duration = Duration::from_secs(2);
    const TOKEN_REFUSED: &'static str = "the product closed its standard input before it took the control token and did not exit; it was stopped";
    const NO_STDIN: &'static str = "the product has no standard input";
    const NO_STDOUT: &'static str = "the product has no standard output";

    pub fn spawn(binary: &Path, arguments: &[String]) -> Result<(Child, LinkSink), String> {
        let mut child = Command::new(binary)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("cannot run {}: {error}", binary.display()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| String::from(Self::NO_STDIN))?;
        Ok((child, Box::new(stdin)))
    }

    pub async fn start(
        child: Child,
        mut sink: LinkSink,
        token: &ControlToken,
    ) -> Result<Started, String> {
        let written = Self::hand_over(&mut sink, token).await;
        Self::after_hand_over(child, sink, written).await
    }

    pub async fn exited(&mut self) -> ProductExit {
        let status = self.child.wait().await;
        status.map_or(ProductExit::failed(), ProductExit::from_status)
    }

    pub fn take_link(&mut self) -> Result<(LinkSink, LinkSource), String> {
        let writer = self
            .stdin
            .take()
            .ok_or_else(|| String::from(Self::NO_STDIN))?;
        let reader = self
            .child
            .stdout
            .take()
            .ok_or_else(|| String::from(Self::NO_STDOUT))?;
        Ok((writer, Box::new(reader)))
    }

    fn close_stdin(&mut self) {
        self.stdin = None;
    }

    pub async fn stop_within(&mut self, wait: Duration) -> ProductExit {
        self.close_stdin();
        let ended = tokio::time::timeout(wait, self.child.wait()).await;
        let status = Self::status_or_kill(&mut self.child, ended).await;
        status.map_or(ProductExit::failed(), ProductExit::from_status)
    }

    pub async fn stop_on_request(
        &mut self,
        wait: Duration,
        second_stop: impl Future<Output = ()>,
    ) -> StopEnd {
        self.close_stdin();
        let end = Self::wait_or_cut(&mut self.child, wait, second_stop).await;
        Self::kill_unless_ended(&mut self.child, end).await;
        end
    }

    async fn wait_or_cut(
        child: &mut Child,
        wait: Duration,
        second_stop: impl Future<Output = ()>,
    ) -> StopEnd {
        tokio::select! {
            ended = tokio::time::timeout(wait, child.wait()) => Self::end_of_wait(ended.is_ok()),
            () = second_stop => StopEnd::CutShort,
        }
    }

    fn end_of_wait(ended: bool) -> StopEnd {
        if ended {
            return StopEnd::Ended;
        }
        StopEnd::KilledAfterWait
    }

    async fn kill_unless_ended(child: &mut Child, end: StopEnd) {
        if end == StopEnd::Ended {
            return;
        }
        let _ = Self::kill(child).await;
    }

    async fn hand_over(sink: &mut LinkSink, token: &ControlToken) -> io::Result<()> {
        sink.write_all(token.stdin_line().as_bytes()).await?;
        sink.flush().await
    }

    async fn after_hand_over(
        child: Child,
        sink: LinkSink,
        written: io::Result<()>,
    ) -> Result<Started, String> {
        match written {
            Ok(()) => Ok(Started::Running(Box::new(Self {
                child,
                stdin: Some(sink),
            }))),
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {
                Self::token_refused(child).await
            }
            Err(error) => Self::hand_over_failed(child, &error).await,
        }
    }

    async fn token_refused(mut child: Child) -> Result<Started, String> {
        let ended = tokio::time::timeout(Self::TOKEN_REFUSED_WAIT, child.wait()).await;
        match ended {
            Ok(Ok(status)) => Ok(Started::ExitedEarly(ProductExit::from_status(status))),
            _ => {
                let _ = Self::kill(&mut child).await;
                Err(String::from(Self::TOKEN_REFUSED))
            }
        }
    }

    async fn hand_over_failed(mut child: Child, error: &io::Error) -> Result<Started, String> {
        let _ = Self::kill(&mut child).await;
        Err(format!(
            "cannot hand the control token to the product: {error}"
        ))
    }

    async fn status_or_kill(
        child: &mut Child,
        ended: Result<io::Result<ExitStatus>, tokio::time::error::Elapsed>,
    ) -> io::Result<ExitStatus> {
        match ended {
            Ok(status) => status,
            Err(_) => Self::kill(child).await,
        }
    }

    async fn kill(child: &mut Child) -> io::Result<ExitStatus> {
        child.kill().await?;
        child.wait().await
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::Path;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    use std::time::{Duration, Instant};

    use tokio::io::{AsyncReadExt as _, AsyncWrite};
    use tokio::process::Child;

    use super::ProductProcess;
    use crate::control_token::ControlToken;
    use crate::started::Started;

    struct BrokenPipeSink;

    impl AsyncWrite for BrokenPipeSink {
        fn poll_write(
            self: Pin<&mut Self>,
            _context: &mut Context<'_>,
            _bytes: &[u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Ready(Err(io::Error::from(io::ErrorKind::BrokenPipe)))
        }

        fn poll_flush(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    struct ChildPrograms;

    impl ChildPrograms {
        const CHILD_LIFE: Duration = Duration::from_mins(10);
        const GONE_WAIT: Duration = Duration::from_mins(2);
        const GONE_POLL: Duration = Duration::from_millis(50);

        fn start(program: &str, arguments: &[&str]) -> Child {
            let arguments: Vec<String> = arguments
                .iter()
                .map(|argument| (*argument).to_owned())
                .collect();
            let (child, _real_stdin) =
                ProductProcess::spawn(Path::new(program), &arguments).expect("spawn the child");
            child
        }

        #[cfg(unix)]
        fn exits_with_5() -> Child {
            Self::start("/bin/sh", &["-c", "exit 5"])
        }

        #[cfg(windows)]
        fn exits_with_5() -> Child {
            Self::start("cmd.exe", &["/d", "/c", "exit 5"])
        }

        #[cfg(unix)]
        fn prints() -> Child {
            Self::start("/bin/sh", &["-c", "echo piped"])
        }

        #[cfg(windows)]
        fn prints() -> Child {
            Self::start("cmd.exe", &["/d", "/c", "echo piped"])
        }

        #[cfg(unix)]
        fn hangs() -> Child {
            Self::start("/bin/sh", &["-c", "exec sleep 600"])
        }

        #[cfg(windows)]
        fn hangs() -> Child {
            Self::start("ping.exe", &["-n", "601", "127.0.0.1"])
        }

        #[cfg(unix)]
        fn is_running(pid: u32) -> bool {
            std::process::Command::new("/bin/kill")
                .args(["-0", &pid.to_string()])
                .status()
                .expect("/bin/kill -0")
                .success()
        }

        #[cfg(windows)]
        fn is_running(pid: u32) -> bool {
            let output = std::process::Command::new("tasklist")
                .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
                .output()
                .expect("tasklist");
            String::from_utf8_lossy(&output.stdout).contains(&format!("\"{pid}\""))
        }

        fn is_gone_within_the_wait(pid: u32) -> bool {
            let begun = Instant::now();
            while begun.elapsed() < Self::GONE_WAIT {
                if !Self::is_running(pid) {
                    return true;
                }
                std::thread::sleep(Self::GONE_POLL);
            }
            !Self::is_running(pid)
        }
    }

    #[tokio::test]
    async fn a_product_that_exits_before_it_takes_the_token_gives_its_own_code() {
        let token = ControlToken::fresh().expect("token");
        let mut child = ChildPrograms::exits_with_5();
        child.wait().await.expect("the product exits");
        let started = ProductProcess::start(child, Box::new(BrokenPipeSink), &token).await;
        assert!(matches!(started, Ok(Started::ExitedEarly(exit)) if exit.code == 5));
    }

    #[tokio::test]
    async fn a_product_that_refuses_the_token_and_hangs_is_stopped_within_the_bound() {
        let token = ControlToken::fresh().expect("token");
        let child = ChildPrograms::hangs();
        let pid = child.id().expect("the product's pid");
        let begun = Instant::now();
        let started = ProductProcess::start(child, Box::new(BrokenPipeSink), &token).await;
        let elapsed = begun.elapsed();
        let message = started.err().expect("the start is refused");
        assert!(
            message.contains("did not exit; it was stopped"),
            "{message}"
        );
        assert!(elapsed < ChildPrograms::CHILD_LIFE, "{elapsed:?}");
        assert!(
            ChildPrograms::is_gone_within_the_wait(pid),
            "the product {pid} is still running"
        );
    }

    #[tokio::test]
    async fn the_product_output_is_piped_to_the_launcher() {
        let mut child = ChildPrograms::prints();
        let mut output = child.stdout.take().expect("a piped standard output");
        let mut text = String::new();
        output
            .read_to_string(&mut text)
            .await
            .expect("read the output");
        assert_eq!(text.trim_end(), "piped");
    }
}
