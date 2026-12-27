use crate::running_group::RunningGroup;
use command_group::{AsyncCommandGroup, AsyncGroupChild};
use std::io;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{ChildStderr, ChildStdout, Command};
use tokio::time::{Instant, timeout_at};

struct ReserveLimits;

impl ReserveLimits {
    const MAXIMUM_CLEANUP: Duration = Duration::from_millis(250);
    const MAXIMUM_SYNC_JOIN: Duration = Duration::from_millis(100);
}

#[derive(Clone, Default)]
struct LifecycleTracker {
    #[cfg(test)]
    active_drains: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(test)]
    active_sync_supervisors: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

#[cfg(test)]
struct ActiveGuard(std::sync::Arc<std::sync::atomic::AtomicUsize>);

#[cfg(test)]
impl ActiveGuard {
    fn new(counter: std::sync::Arc<std::sync::atomic::AtomicUsize>) -> Self {
        counter.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        Self(counter)
    }
}

#[cfg(test)]
impl Drop for ActiveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    }
}

#[derive(Debug)]
pub struct ToolOutput {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[derive(Default)]
pub struct PartialOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl std::fmt::Debug for PartialOutput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PartialOutput")
            .field("stdout", &String::from_utf8_lossy(&self.stdout))
            .field("stderr", &String::from_utf8_lossy(&self.stderr))
            .finish()
    }
}

#[derive(Debug)]
pub enum ToolError {
    Spawn(io::Error),
    Wait(io::Error),
    TimedOut(#[cfg_attr(not(test), allow(dead_code))] PartialOutput),
    Pipe(io::Error),
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn(error) => write!(formatter, "cannot spawn tool: {error}"),
            Self::Wait(error) => write!(formatter, "cannot wait for tool: {error}"),
            Self::TimedOut(_) => formatter.write_str("tool exceeded its deadline"),
            Self::Pipe(error) => write!(formatter, "cannot drain tool output: {error}"),
        }
    }
}

pub fn run<'command>(
    command: &'command mut Command,
    timeout: Duration,
    output_limit: usize,
) -> std::pin::Pin<
    Box<dyn std::future::Future<Output = Result<ToolOutput, ToolError>> + Send + 'command>,
> {
    Box::pin(run_owned(
        command,
        timeout,
        output_limit,
        LifecycleTracker::default(),
    ))
}

async fn run_owned(
    command: &mut Command,
    timeout: Duration,
    output_limit: usize,
    tracker: LifecycleTracker,
) -> Result<ToolOutput, ToolError> {
    let deadline = Instant::now() + timeout;
    let cleanup = cleanup_reserve(timeout);
    let leader_deadline = deadline - cleanup;
    let tree_deadline = deadline - cleanup / 2;
    let mut child = spawn_group(command)?;
    let _running = RunningGroup::enter(child.id());
    let (stdout, stderr) = take_output_pipes(&mut child)?;
    let stdout_drain = drain(stdout, output_limit, tracker.clone());
    let stderr_drain = drain(stderr, output_limit, tracker);
    tokio::pin!(stdout_drain, stderr_drain);
    let mut stdout_result = None;
    let mut stderr_result = None;
    let leader_outcome = {
        let wait = child.inner().wait();
        tokio::pin!(wait);
        loop {
            tokio::select! {
                biased;
                result = &mut wait => break result.map_err(ToolError::Wait),
                result = &mut stdout_drain, if stdout_result.is_none() => {
                    stdout_result = Some(result);
                }
                result = &mut stderr_drain, if stderr_result.is_none() => {
                    stderr_result = Some(result);
                }
                () = tokio::time::sleep_until(leader_deadline) => {
                    break Err(ToolError::TimedOut(PartialOutput::default()));
                }
            }
        }
    };
    if !settle_tree_until(&mut child, tree_deadline).await {
        return Err(ToolError::TimedOut(PartialOutput::default()));
    }

    while stdout_result.is_none() || stderr_result.is_none() {
        tokio::select! {
            biased;
            result = &mut stdout_drain, if stdout_result.is_none() => {
                stdout_result = Some(result);
            }
            result = &mut stderr_drain, if stderr_result.is_none() => {
                stderr_result = Some(result);
            }
            () = tokio::time::sleep_until(deadline) => {
                return Err(ToolError::TimedOut(PartialOutput::default()));
            }
        }
    }
    let stdout = drained_bytes(stdout_result, "stdout drain did not settle");
    let stderr = drained_bytes(stderr_result, "stderr drain did not settle");
    let status = match leader_outcome {
        Ok(status) => status,
        Err(ToolError::TimedOut(_)) => {
            return Err(ToolError::TimedOut(PartialOutput {
                stdout: stdout.unwrap_or_default(),
                stderr: stderr.unwrap_or_default(),
            }));
        }
        Err(error) => return Err(error),
    };
    let stdout = stdout?;
    let stderr = stderr?;
    Ok(ToolOutput {
        status,
        stdout,
        stderr,
    })
}

fn spawn_group(command: &mut Command) -> Result<AsyncGroupChild, ToolError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
        .group()
        .kill_on_drop(true)
        .spawn()
        .map_err(ToolError::Spawn)
}

fn take_output_pipes(child: &mut AsyncGroupChild) -> Result<(ChildStdout, ChildStderr), ToolError> {
    let Some(stdout) = child.inner().stdout.take() else {
        return Err(ToolError::Pipe(io::Error::other(
            "tool stdout pipe was not available",
        )));
    };
    let Some(stderr) = child.inner().stderr.take() else {
        return Err(ToolError::Pipe(io::Error::other(
            "tool stderr pipe was not available",
        )));
    };
    Ok((stdout, stderr))
}

fn drained_bytes(
    drain_result: Option<io::Result<(Vec<u8>, bool)>>,
    unsettled_message: &'static str,
) -> Result<Vec<u8>, ToolError> {
    let Some(drain_result) = drain_result else {
        return Err(ToolError::Pipe(io::Error::other(unsettled_message)));
    };
    let (bytes, _truncated) = drain_result.map_err(ToolError::Pipe)?;
    Ok(bytes)
}

async fn drain(
    mut pipe: impl AsyncRead + Unpin,
    output_limit: usize,
    tracker: LifecycleTracker,
) -> io::Result<(Vec<u8>, bool)> {
    #[cfg(test)]
    let _active = ActiveGuard::new(tracker.active_drains);
    #[cfg(not(test))]
    let _ = tracker;
    let mut retained = Vec::with_capacity(output_limit.min(8 * 1_024));
    let mut buffer = [0_u8; 8 * 1_024];
    let mut truncated = false;
    loop {
        let read = pipe.read(&mut buffer).await?;
        if read == 0 {
            return Ok((retained, truncated));
        }
        let remaining = output_limit.saturating_sub(retained.len());
        retained.extend_from_slice(&buffer[..read.min(remaining)]);
        truncated |= read > remaining;
    }
}

async fn settle_tree_until(child: &mut AsyncGroupChild, deadline: Instant) -> bool {
    let _ = child.start_kill();
    matches!(timeout_at(deadline, child.wait()).await, Ok(Ok(_)))
}

pub fn run_sync(
    command: &mut std::process::Command,
    timeout: Duration,
    output_limit: usize,
) -> Result<ToolOutput, ToolError> {
    run_sync_owned(command, timeout, output_limit, LifecycleTracker::default())
}

fn run_sync_owned(
    command: &mut std::process::Command,
    timeout: Duration,
    output_limit: usize,
    tracker: LifecycleTracker,
) -> Result<ToolOutput, ToolError> {
    let deadline = std::time::Instant::now() + timeout;
    let join_reserve = (timeout / 4).min(ReserveLimits::MAXIMUM_SYNC_JOIN);
    let inner_deadline = deadline.checked_sub(join_reserve).unwrap_or(deadline);
    let owned = std::mem::replace(
        command,
        std::process::Command::new("__yckr_consumed_command__"),
    );
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let supervisor = std::thread::Builder::new()
        .name(String::from("yckr-tool-supervisor"))
        .spawn(move || {
            #[cfg(test)]
            let _active = ActiveGuard::new(tracker.active_sync_supervisors.clone());
            let result = run_on_new_runtime(owned, inner_deadline, output_limit, tracker);
            let _ = sender.send(result);
        })
        .map_err(ToolError::Spawn)?;
    let wait_time = inner_deadline.saturating_duration_since(std::time::Instant::now());
    let message = receiver.recv_timeout(wait_time);
    while !supervisor.is_finished() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    supervisor
        .join()
        .map_err(|_| ToolError::Pipe(io::Error::other("tool supervisor panicked")))?;
    match message {
        Ok(result) => result,
        Err(_) => receiver
            .try_recv()
            .unwrap_or(Err(ToolError::TimedOut(PartialOutput::default()))),
    }
}

fn run_on_new_runtime(
    command: std::process::Command,
    deadline: std::time::Instant,
    output_limit: usize,
    tracker: LifecycleTracker,
) -> Result<ToolOutput, ToolError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(ToolError::Spawn)?;
    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
    let mut command = Command::from(command);
    runtime.block_on(run_owned(&mut command, remaining, output_limit, tracker))
}

fn cleanup_reserve(timeout: Duration) -> Duration {
    (timeout / 4).min(ReserveLimits::MAXIMUM_CLEANUP)
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::expect_used)]
    use super::{LifecycleTracker, ToolError, run, run_owned, run_sync_owned};
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    use tokio::process::Command;

    const DESCENDANT_LIFE: Duration = Duration::from_mins(10);
    const GENEROUS_LIMIT: Duration = Duration::from_mins(2);
    const FIRST_DEADLINE: Duration = Duration::from_secs(1);
    const LONGEST_DEADLINE: Duration = Duration::from_secs(32);
    const POLL_STEP: Duration = Duration::from_millis(20);

    fn deadlines() -> impl Iterator<Item = Duration> {
        std::iter::successors(Some(FIRST_DEADLINE), |deadline| Some(*deadline * 2))
            .take_while(|deadline| *deadline <= LONGEST_DEADLINE)
    }

    fn descendant_script(rest: &str) -> String {
        format!("sleep {} & echo $!; {rest}", DESCENDANT_LIFE.as_secs())
    }

    fn test_lock() -> &'static tokio::sync::Mutex<()> {
        static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        &TEST_LOCK
    }

    fn process_exists(pid: u32) -> bool {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    fn assert_process_gone(pid: u32) {
        let started = Instant::now();
        while started.elapsed() < GENEROUS_LIMIT {
            if !process_exists(pid) {
                return;
            }
            std::thread::sleep(POLL_STEP);
        }
        panic!("descendant {pid} survived cleanup");
    }

    fn first_line_pid(stdout: &[u8]) -> u32 {
        String::from_utf8_lossy(stdout)
            .lines()
            .next()
            .expect("child pid")
            .parse::<u32>()
            .expect("numeric pid")
    }

    fn active_count(counter: &std::sync::atomic::AtomicUsize) -> usize {
        counter.load(std::sync::atomic::Ordering::Acquire)
    }

    #[tokio::test]
    async fn successful_parent_cannot_leave_a_descendant_or_unbounded_output() {
        let _serial = test_lock().lock().await;
        let mut command = Command::new("sh");
        command.args(["-c", &descendant_script("yes x | head -c 131072")]);
        let output = run(&mut command, GENEROUS_LIMIT, 1_024)
            .await
            .expect("supervised output");
        assert!(output.status.success());
        assert_eq!(output.stdout.len(), 1_024);
        let pid = first_line_pid(&output.stdout);
        assert_process_gone(pid);
    }

    async fn output_before(deadline: Duration, tracker: &LifecycleTracker) -> Vec<u8> {
        let mut command = Command::new("sh");
        command.args(["-c", &descendant_script("wait")]);
        let error = Box::pin(run_owned(&mut command, deadline, 1_024, tracker.clone()))
            .await
            .expect_err("deadline");
        let ToolError::TimedOut(partial) = error else {
            panic!("expected a deadline failure, got {error:?}");
        };
        partial.stdout
    }

    async fn output_before_a_deadline(tracker: &LifecycleTracker) -> Vec<u8> {
        for deadline in deadlines() {
            let stdout = output_before(deadline, tracker).await;
            if !stdout.is_empty() {
                return stdout;
            }
        }
        panic!("no deadline kept the output that the command wrote before it");
    }

    #[tokio::test]
    async fn deadline_kills_and_reaps_the_process_group() {
        let _serial = test_lock().lock().await;
        let started = Instant::now();
        let tracker = LifecycleTracker::default();
        let stdout = output_before_a_deadline(&tracker).await;
        assert!(started.elapsed() < DESCENDANT_LIFE);
        assert_process_gone(first_line_pid(&stdout));
        assert_eq!(
            active_count(&tracker.active_drains),
            0,
            "drain futures survived async return"
        );
    }

    #[test]
    fn synchronous_deadline_and_success_cleanup_are_bounded() {
        let _serial = test_lock().blocking_lock();
        let tracker = LifecycleTracker::default();
        let mut success = std::process::Command::new("sh");
        success.args(["-c", &descendant_script("yes x | head -c 131072")]);
        let output = run_sync_owned(&mut success, GENEROUS_LIMIT, 1_024, tracker.clone())
            .expect("synchronous supervised output");
        assert!(output.status.success());
        assert_eq!(output.stdout.len(), 1_024);
        let pid = first_line_pid(&output.stdout);
        assert_process_gone(pid);

        let started = Instant::now();
        let mut timeout = std::process::Command::new("sh");
        timeout.args(["-c", &descendant_script("wait")]);
        assert!(matches!(
            run_sync_owned(
                &mut timeout,
                Duration::from_millis(100),
                1_024,
                tracker.clone(),
            ),
            Err(ToolError::TimedOut(_))
        ));
        assert!(started.elapsed() < DESCENDANT_LIFE);
        assert_eq!(
            active_count(&tracker.active_drains),
            0,
            "sync drain futures survived return"
        );
        assert_eq!(
            active_count(&tracker.active_sync_supervisors),
            0,
            "sync supervisor thread survived return"
        );
    }
}

#[cfg(test)]
mod input_tests {
    #![allow(clippy::expect_used)]
    use super::{ToolError, ToolOutput, run, run_sync};
    use std::io::PipeWriter;
    use std::time::Duration;

    const DEADLINE: Duration = Duration::from_mins(2);
    const OUTPUT_LIMIT: usize = 1_024;
    const CHILD: &str = "sort";

    fn open_input_command() -> (std::process::Command, PipeWriter) {
        let (open_input, input_writer) = std::io::pipe().expect("input pipe");
        let mut command = std::process::Command::new(CHILD);
        command.stdin(open_input);
        (command, input_writer)
    }

    fn assert_ended_before_the_deadline(result: Result<ToolOutput, ToolError>) {
        let output = result.expect("the child ends without waiting for input");
        assert!(output.status.success());
        assert!(output.stdout.is_empty());
    }

    #[tokio::test]
    async fn a_child_gets_end_of_input_at_once_through_run() {
        let (command, _input_writer) = open_input_command();
        let mut command = tokio::process::Command::from(command);
        let result = run(&mut command, DEADLINE, OUTPUT_LIMIT).await;
        assert_ended_before_the_deadline(result);
    }

    #[test]
    fn a_child_gets_end_of_input_at_once_through_run_sync() {
        let (mut command, _input_writer) = open_input_command();
        let result = run_sync(&mut command, DEADLINE, OUTPUT_LIMIT);
        assert_ended_before_the_deadline(result);
    }
}
