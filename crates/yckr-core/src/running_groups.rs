use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

pub struct RunningGroups {
    leaders: Mutex<BTreeSet<u32>>,
}

impl RunningGroups {
    pub fn end_all() {
        let leaders = Self::shared().leader_set().clone();
        Self::end_each(leaders);
    }

    pub(crate) fn enter(leader: u32) {
        let _added = Self::shared().leader_set().insert(leader);
    }

    pub(crate) fn leave(leader: u32) {
        let _removed = Self::shared().leader_set().remove(&leader);
    }

    fn shared() -> &'static Self {
        static SHARED: OnceLock<RunningGroups> = OnceLock::new();
        SHARED.get_or_init(|| Self {
            leaders: Mutex::new(BTreeSet::new()),
        })
    }

    fn leader_set(&self) -> MutexGuard<'_, BTreeSet<u32>> {
        self.leaders.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn end_each(leaders: BTreeSet<u32>) {
        for leader in leaders {
            Self::end(leader);
        }
    }

    #[cfg(unix)]
    const KILL_PROGRAMS: [&'static str; 2] = ["/bin/kill", "/usr/bin/kill"];

    #[cfg(unix)]
    fn end(leader: u32) {
        let group = format!("-{leader}");
        let _ended = std::process::Command::new(Self::kill_program())
            .args(["-KILL", "--", &group])
            .status();
    }

    #[cfg(unix)]
    fn kill_program() -> &'static str {
        let found = Self::KILL_PROGRAMS
            .into_iter()
            .find(|program| std::path::Path::new(program).exists());
        found.unwrap_or(Self::KILL_PROGRAMS[0])
    }

    #[cfg(not(unix))]
    fn end(_leader: u32) {}
}

#[cfg(all(test, unix))]
mod tests {
    use super::RunningGroups;
    use crate::running_group::RunningGroup;
    use std::os::unix::process::CommandExt as _;
    use std::time::{Duration, Instant};

    const END_BOUND: Duration = Duration::from_secs(5);

    const SLEEP_PROGRAM: &str = "/bin/sleep";
    const EMPTY_PATH_TEST: &str =
        "running_groups::tests::ending_all_groups_ends_every_running_group";

    fn sleeping_group() -> std::process::Child {
        std::process::Command::new(SLEEP_PROGRAM)
            .arg("30")
            .process_group(0)
            .spawn()
            .expect("sleep starts")
    }

    #[test]
    fn a_running_group_is_known_until_it_is_dropped() {
        let mut child = sleeping_group();
        let leader = child.id();
        let running = RunningGroup::enter(Some(leader));
        let known = RunningGroups::shared().leader_set().contains(&leader);
        drop(running);
        let forgotten = !RunningGroups::shared().leader_set().contains(&leader);
        RunningGroups::end(leader);
        let _waited = child.wait();
        assert_eq!((known, forgotten), (true, true));
    }

    #[test]
    fn ending_a_group_ends_its_leader_at_once() {
        let mut child = sleeping_group();
        let started = Instant::now();
        RunningGroups::end(child.id());
        let status = child.wait().expect("sleep is waited for");
        assert!(!status.success());
        assert!(started.elapsed() < END_BOUND, "{:?}", started.elapsed());
    }

    #[test]
    fn ending_all_groups_ends_every_running_group() {
        let mut child = sleeping_group();
        let _running = RunningGroup::enter(Some(child.id()));
        let started = Instant::now();
        RunningGroups::end_all();
        let status = child.wait().expect("sleep is waited for");
        assert!(!status.success());
        assert!(started.elapsed() < END_BOUND, "{:?}", started.elapsed());
    }

    #[test]
    fn ending_all_groups_works_with_an_empty_path() {
        let test_binary = std::env::current_exe().expect("test binary path");
        let output = std::process::Command::new(test_binary)
            .args(["--exact", EMPTY_PATH_TEST, "--test-threads=1"])
            .env("PATH", "")
            .output()
            .expect("test binary runs");
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(output.status.success(), "{text}");
        assert!(text.contains("1 passed"), "{text}");
    }
}

#[cfg(test)]
mod forced_exit_tests {
    use super::RunningGroups;
    use crate::external_command;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    const PID_FILE_VARIABLE: &str = "YCKR_FORCED_EXIT_PID_FILE";
    const HELPER_TEST: &str = "running_groups::forced_exit_tests::forced_exit_helper";
    const TOOL_TIMEOUT: Duration = Duration::from_secs(60);
    const WAIT_BOUND: Duration = Duration::from_secs(20);
    const POLL_STEP: Duration = Duration::from_millis(50);
    const FORCED_EXIT_CODE: i32 = 130;

    #[cfg(unix)]
    fn sleeping_tool(pid_file: &Path) -> std::process::Command {
        let script = format!("echo $$ > '{}'; exec /bin/sleep 30", pid_file.display());
        let mut command = std::process::Command::new("/bin/sh");
        command.args(["-c", &script]);
        command
    }

    #[cfg(windows)]
    fn sleeping_tool(pid_file: &Path) -> std::process::Command {
        let script = format!(
            "Set-Content -LiteralPath '{}' -Value $PID; Start-Sleep -Seconds 30",
            pid_file.display()
        );
        let mut command = std::process::Command::new("powershell.exe");
        command.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        command
    }

    #[cfg(unix)]
    fn tool_is_running(pid: u32) -> bool {
        std::process::Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    #[cfg(windows)]
    fn tool_is_running(pid: u32) -> bool {
        let filter = format!("PID eq {pid}");
        let output = std::process::Command::new("tasklist.exe")
            .args(["/FI", &filter, "/NH", "/FO", "CSV"])
            .output()
            .expect("tasklist runs");
        String::from_utf8_lossy(&output.stdout).contains(&format!("\"{pid}\""))
    }

    fn read_pid(pid_file: &Path) -> Option<u32> {
        std::fs::read_to_string(pid_file).ok()?.trim().parse().ok()
    }

    fn wait_for_pid(pid_file: &Path) -> u32 {
        let started = Instant::now();
        while started.elapsed() < WAIT_BOUND {
            if let Some(pid) = read_pid(pid_file) {
                return pid;
            }
            std::thread::sleep(POLL_STEP);
        }
        panic!("the tool never wrote {}", pid_file.display());
    }

    fn wait_until_gone(pid: u32) -> bool {
        let started = Instant::now();
        while started.elapsed() < WAIT_BOUND {
            if !tool_is_running(pid) {
                return true;
            }
            std::thread::sleep(POLL_STEP);
        }
        false
    }

    #[test]
    #[ignore = "helper process for a_forced_exit_ends_a_running_tool"]
    fn forced_exit_helper() {
        let pid_file = PathBuf::from(std::env::var(PID_FILE_VARIABLE).expect("pid file variable"));
        let tool_file = pid_file.clone();
        let _tool = std::thread::spawn(move || {
            let mut command = sleeping_tool(&tool_file);
            external_command::run_sync(&mut command, TOOL_TIMEOUT, usize::MAX)
        });
        let _pid = wait_for_pid(&pid_file);
        RunningGroups::end_all();
        std::process::exit(FORCED_EXIT_CODE);
    }

    #[test]
    fn a_forced_exit_ends_a_running_tool() {
        let folder = tempfile::tempdir().expect("temporary folder");
        let pid_file = folder.path().join("tool.pid");
        let test_binary = std::env::current_exe().expect("test binary path");
        let output = std::process::Command::new(test_binary)
            .args(["--ignored", "--exact", HELPER_TEST, "--test-threads=1"])
            .env(PID_FILE_VARIABLE, &pid_file)
            .output()
            .expect("helper runs");
        let pid = read_pid(&pid_file).expect("the helper started the tool");
        let gone = wait_until_gone(pid);
        assert_eq!(output.status.code(), Some(FORCED_EXIT_CODE), "{output:?}");
        assert!(gone, "tool {pid} still runs after the forced exit");
    }
}
