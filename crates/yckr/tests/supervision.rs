#![cfg(feature = "test-product")]

#[path = "support/engine_cache.rs"]
mod engine_cache;

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use engine_cache::EngineCache;

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    const VERSION: &'static str = EngineCache::VERSION;
    const WAIT: Duration = Duration::from_mins(2);
    #[cfg(unix)]
    const BETWEEN_INTERRUPTS: Duration = Duration::from_millis(300);
    #[cfg(unix)]
    const CRASHES_BEFORE_A_LONG_WAIT: usize = 4;
    const REQUESTS_FOR_TWO_MISSED_ANSWERS: usize = 3;
    const LOG_LINE: &'static str = "yckr-test-product: a log line on standard error";

    fn new(name: &str) -> Self {
        let root = EngineCache::project_root(&format!("supervision-{name}"));
        EngineCache::install_version(&root, "kw", "kwyckr", EngineCache::VERSION, None);
        EngineCache::install_version(&root, "k", "kyckr", EngineCache::VERSION, None);
        Self { root }
    }

    fn command(&self, flag: &str, name: &str, mode: &str, extra: &[&str]) -> Command {
        let version_flag = format!("--{flag}-version");
        let product_flag = format!("--{flag}");
        let mut arguments = vec![
            product_flag.as_str(),
            version_flag.as_str(),
            Self::VERSION,
            "serve",
        ];
        arguments.extend_from_slice(extra);
        let mut command = Command::new(env!("CARGO_BIN_EXE_yckr"));
        command
            .args(arguments)
            .current_dir(&self.root)
            .env("SANDBOX", &self.root)
            .env("YCKR_TEST_NAME", name)
            .env("YCKR_TEST_MODE", mode)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        EngineCache::use_machine_home(&mut command, &self.root, None);
        command
    }

    fn start(&self, flag: &str, name: &str, mode: &str, extra: &[&str]) -> Child {
        self.command(flag, name, mode, extra)
            .spawn()
            .expect("start yckr")
    }

    fn run(&self, flag: &str, name: &str, mode: &str) -> Output {
        self.command(flag, name, mode, &[])
            .output()
            .expect("run yckr")
    }

    fn run_unsupervised(&self, arguments: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_yckr"));
        command
            .args(["--kw", "--kw-version", Self::VERSION])
            .args(arguments)
            .current_dir(&self.root)
            .env("SANDBOX", &self.root)
            .env("YCKR_TEST_MODE", "exit-before-ready");
        EngineCache::use_machine_home(&mut command, &self.root, None);
        command.output().expect("run yckr")
    }

    fn combined(&self, command: &str, extra: &[&str], modes: &[(&str, &str)]) -> Command {
        let mut arguments = vec!["--kw", "--k"];
        arguments.push(command);
        arguments.extend_from_slice(extra);
        self.bare(&arguments, modes)
    }

    fn bare(&self, arguments: &[&str], modes: &[(&str, &str)]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_yckr"));
        command
            .args(["--kw-version", Self::VERSION, "--k-version", Self::VERSION])
            .args(arguments)
            .current_dir(&self.root)
            .env("SANDBOX", &self.root)
            .env_remove("YCKR_TEST_NAME")
            .env_remove("YCKR_TEST_MODE")
            .env_remove("NODE_ENV")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        EngineCache::use_machine_home(&mut command, &self.root, None);
        for (name, value) in modes {
            command.env(name, value);
        }
        command
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.file(name)).unwrap_or_default()
    }

    fn wait_for(&self, ready: impl Fn(&Self) -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < Self::WAIT {
            if ready(self) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[cfg(unix)]
    fn stop(child: Child) -> Output {
        let status = Command::new("/bin/kill")
            .args(["-TERM", &child.id().to_string()])
            .status()
            .expect("send TERM");
        assert!(status.success());
        child.wait_with_output().expect("wait for yckr")
    }

    #[cfg(unix)]
    fn signal(child: &Child, name: &str) {
        let status = Command::new("/bin/kill")
            .args([&format!("-{name}"), &child.id().to_string()])
            .status()
            .expect("send the signal");
        assert!(status.success());
    }

    #[cfg(unix)]
    fn interrupt_until_it_ends(mut child: Child) -> Output {
        let begun = Instant::now();
        while begun.elapsed() < Self::WAIT && child.try_wait().expect("check yckr").is_none() {
            Self::signal(&child, "INT");
            std::thread::sleep(Self::BETWEEN_INTERRUPTS);
        }
        Self::finish(child, Self::WAIT)
    }

    #[cfg(unix)]
    fn runs_of(&self, product: &str) -> usize {
        self.text(&format!("pid-{product}")).lines().count()
    }

    #[cfg(unix)]
    fn last_pid(&self, product: &str) -> u32 {
        self.text(&format!("pid-{product}"))
            .lines()
            .last()
            .unwrap_or_default()
            .trim()
            .parse()
            .expect("the product's pid")
    }

    fn release(&self, child: Child) -> Output {
        fs::write(self.file("release"), "").expect("write the release file");
        Self::finish(child, Self::WAIT)
    }

    fn finish(mut child: Child, bound: Duration) -> Output {
        let begun = Instant::now();
        while begun.elapsed() < bound {
            if child.try_wait().expect("check yckr").is_some() {
                return child.wait_with_output().expect("read yckr's output");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
        let output = child.wait_with_output().expect("read yckr's output");
        panic!(
            "yckr did not end within {} s: {}",
            bound.as_secs(),
            text(&output.stderr)
        );
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_supervised_product_prints_its_link_line() {
    let sandbox = Sandbox::new("link");
    let child = sandbox.start("kw", "kwyckr", "serve-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let output = sandbox.release(child);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(
        message.contains("yckr: running kwyckr 0.0.0-test (sha256 "),
        "{message}"
    );
    assert!(
        message.contains("yckr: kwyckr 0.0.0-test (abc1234) ready at 127.0.0.1:41234"),
        "{message}"
    );
    assert!(sandbox.file("stopped").exists());
}

#[cfg(unix)]
#[test]
fn sigterm_stops_a_supervised_product_within_one_grace() {
    let sandbox = Sandbox::new("link");
    let child = sandbox.start("kw", "kwyckr", "serve", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let output = Sandbox::stop(child);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(
        message.contains("yckr: running kwyckr 0.0.0-test (sha256 "),
        "{message}"
    );
    assert!(
        message.contains("yckr: kwyckr 0.0.0-test (abc1234) ready at 127.0.0.1:41234"),
        "{message}"
    );
    assert!(sandbox.file("stopped").exists());
}

#[cfg(windows)]
fn send_ctrl_break(group: u32) {
    use base64::Engine as _;
    const SCRIPT: &str = "Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public static class ConsoleEvents { [DllImport(\"kernel32.dll\", SetLastError = true)] public static extern bool GenerateConsoleCtrlEvent(uint ctrlEvent, uint processGroupId); }'; if (-not [ConsoleEvents]::GenerateConsoleCtrlEvent(1, [uint32]$env:YCKR_TEST_GROUP)) { exit 1 }";
    let utf16: Vec<u8> = SCRIPT.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
        .env("YCKR_TEST_GROUP", group.to_string())
        .status()
        .expect("run powershell");
    assert!(status.success(), "GenerateConsoleCtrlEvent: {status}");
}

#[cfg(windows)]
#[test]
fn ctrl_break_stops_a_supervised_product_within_one_grace() {
    use std::os::windows::process::CommandExt as _;
    const NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let sandbox = Sandbox::new("break");
    let mut command = sandbox.command("kw", "kwyckr", "serve", &[]);
    command
        .creation_flags(NEW_PROCESS_GROUP)
        .env("YCKR_TEST_WAIT_FOR_CTRL_BREAK", "1");
    let child = command.spawn().expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    send_ctrl_break(child.id());
    let output = Sandbox::finish(child, Sandbox::WAIT);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(
        message.contains("yckr: running kwyckr 0.0.0-test (sha256 "),
        "{message}"
    );
    assert!(
        message.contains("yckr: kwyckr 0.0.0-test (abc1234) ready at 127.0.0.1:41234"),
        "{message}"
    );
    assert!(sandbox.file("stopped").exists());
    assert!(!sandbox.file("stdin-closed").exists());
    assert!(sandbox.file("ctrl-break").exists());
}

#[test]
fn the_launcher_welcomes_a_product_with_the_right_token() {
    let sandbox = Sandbox::new("welcome");
    let child = sandbox.start("kw", "kwyckr", "serve-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let _ = sandbox.release(child);
    assert!(
        sandbox.text("answer").contains("\"kind\":\"ready\""),
        "{}",
        sandbox.text("answer")
    );
}

#[test]
fn quiet_hides_the_routine_lines() {
    let sandbox = Sandbox::new("quiet");
    let child = sandbox.start("kw", "kwyckr", "serve-until-release", &["--quiet"]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let output = sandbox.release(child);
    let message = text(&output.stderr);
    assert!(!message.contains("ready at"), "{message}");
    assert!(!message.contains("yckr: running"), "{message}");
    assert!(!sandbox.text("runs").contains("--quiet"));
}

#[test]
fn a_silent_product_is_reported_once() {
    let sandbox = Sandbox::new("silent-until-release");
    let child = sandbox.start("kw", "kwyckr", "silent-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| {
        sandbox.text("unanswered").lines().count() >= Sandbox::REQUESTS_FOR_TWO_MISSED_ANSWERS
    }));
    let output = sandbox.release(child);
    let message = text(&output.stderr);
    assert_eq!(
        message
            .matches("yckr: kwyckr is not answering status")
            .count(),
        1,
        "{message}"
    );
}

#[test]
fn a_crashed_backend_restarts_on_the_same_port_after_the_printed_wait() {
    let sandbox = Sandbox::new("restart");
    let child = sandbox.start("k", "kyckr", "crash", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.text("runs").lines().count() >= 2));
    let output = Sandbox::finish(child, Sandbox::WAIT);
    let message = text(&output.stderr);
    let runs = sandbox.text("runs");
    let second = runs.lines().nth(1).unwrap_or_default();
    assert!(
        message.contains("yckr: kyckr exited (exit 3), retry in 0.5 s"),
        "{message}"
    );
    assert!(second.contains("--port 41234"), "{runs}");
}

#[test]
fn a_product_that_ends_well_ends_the_launcher_with_its_code() {
    let sandbox = Sandbox::new("finish");
    let output = sandbox.run("kw", "kwyckr", "finish");
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(sandbox.text("runs").lines().count(), 1);
}

#[test]
fn a_product_that_never_got_ready_is_not_restarted() {
    let sandbox = Sandbox::new("never-ready");
    let output = sandbox.run("kw", "kwyckr", "exit-before-ready");
    assert_eq!(output.status.code(), Some(5), "{}", text(&output.stderr));
    assert_eq!(sandbox.text("runs").lines().count(), 1);
}

#[test]
fn a_wrong_token_gets_bad_token() {
    let sandbox = Sandbox::new("bad-token");
    let output = sandbox.run("kw", "kwyckr", "wrong-token");
    let answer = sandbox.text("answer");
    assert_eq!(output.status.code(), Some(4), "{}", text(&output.stderr));
    assert!(answer.contains("\"code\":\"bad_token\""), "{answer}");
}

#[test]
fn the_token_is_never_on_the_command_line_in_the_environment_or_in_the_output() {
    let sandbox = Sandbox::new("secrecy");
    let child = sandbox.start("kw", "kwyckr", "serve-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let output = sandbox.release(child);
    let token = sandbox.text("token-for-test");
    let secrecy = sandbox.text("secrecy");
    assert_eq!(
        secrecy.trim(),
        "token_form=true arguments=false environment=false"
    );
    assert!(!text(&output.stderr).contains(token.trim()));
    assert!(!text(&output.stdout).contains(token.trim()));
}

#[test]
fn the_product_gets_the_control_pipes_and_not_the_launcher_flags() {
    let sandbox = Sandbox::new("arguments");
    let child = sandbox.start("kw", "kwyckr", "serve-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let _ = sandbox.release(child);
    let runs = sandbox.text("runs");
    assert_eq!(runs.lines().next(), Some("serve --control stdio"), "{runs}");
    assert!(!runs.contains("--kw"), "{runs}");
}

#[test]
fn a_short_command_still_replaces_the_launcher_after_the_version_line() {
    let sandbox = Sandbox::new("short");
    let output = sandbox.run_unsupervised(&["build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(5));
    assert!(
        message.contains("yckr: running kwyckr 0.0.0-test (sha256 "),
        "{message}"
    );
    assert!(!sandbox.text("runs").contains("--control"));
}

#[test]
fn a_static_preview_replaces_the_launcher_and_gets_no_control_pipes() {
    let sandbox = Sandbox::new("static-preview");
    let output = sandbox.run_unsupervised(&["preview", ".", "--static", "--port", "0"]);
    let runs = sandbox.text("runs");
    assert_eq!(runs.trim(), "preview . --static --port 0", "{runs}");
    assert_eq!(output.status.code(), Some(5), "{}", text(&output.stderr));
}

#[test]
fn the_engine_lock_does_not_stop_a_second_launcher_of_the_same_version() {
    let sandbox = Sandbox::new("two");
    let first = sandbox.start("kw", "kwyckr", "serve-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let second = sandbox.start("kw", "kwyckr", "serve-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.text("ready").lines().count() >= 2));
    fs::write(sandbox.file("release"), "").expect("write the release file");
    let first_output = Sandbox::finish(first, Sandbox::WAIT);
    let second_output = Sandbox::finish(second, Sandbox::WAIT);
    assert_eq!(first_output.status.code(), Some(0));
    assert_eq!(second_output.status.code(), Some(0));
}

#[test]
fn the_combined_form_starts_the_backend_first_and_the_frontend_after_it_is_ready() {
    let sandbox = Sandbox::new("combined");
    let child = sandbox
        .combined(
            "serve",
            &["."],
            &[("YCKR_TEST_MODE_KWYCKR", "serve-until-release")],
        )
        .spawn()
        .expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready-kwyckr").exists()));
    let output = sandbox.release(child);
    let order: Vec<String> = sandbox.text("order").lines().map(String::from).collect();
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        order,
        ["kyckr start", "kyckr ready", "kwyckr start", "kwyckr ready"],
        "{order:?}"
    );
    assert!(sandbox.file("stopped-kyckr").exists());
    assert!(sandbox.file("stopped-kwyckr").exists());
}

#[test]
fn the_combined_backend_gets_serve_and_the_root_only() {
    let sandbox = Sandbox::new("combined-arguments");
    let child = sandbox
        .combined(
            "dev",
            &["./shop", "--open"],
            &[("YCKR_TEST_MODE_KWYCKR", "serve-until-release")],
        )
        .spawn()
        .expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready-kwyckr").exists()));
    let _ = sandbox.release(child);
    let runs = sandbox.text("runs");
    let backend = runs.lines().next().unwrap_or_default();
    let frontend = runs.lines().nth(1).unwrap_or_default();
    assert_eq!(backend, "serve ./shop --control stdio", "{runs}");
    assert_eq!(frontend, "dev ./shop --open --control stdio", "{runs}");
}

#[test]
fn when_the_frontend_exits_the_backend_stops_and_its_code_is_the_result() {
    let sandbox = Sandbox::new("combined-frontend-exit");
    let output = sandbox
        .combined(
            "serve",
            &["."],
            &[("YCKR_TEST_MODE_KWYCKR", "fail-after-ready")],
        )
        .output()
        .expect("run yckr");
    assert_eq!(output.status.code(), Some(9), "{}", text(&output.stderr));
    assert!(sandbox.file("stopped-kyckr").exists());
}

#[test]
fn when_the_backend_cannot_start_the_frontend_never_starts() {
    let sandbox = Sandbox::new("combined-backend-fails");
    let output = sandbox
        .combined(
            "serve",
            &["."],
            &[("YCKR_TEST_MODE_KYCKR", "exit-before-ready")],
        )
        .output()
        .expect("run yckr");
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(5), "{message}");
    assert!(
        message.contains("yckr: kyckr did not get ready (exit 5)"),
        "{message}"
    );
    assert!(!sandbox.text("order").contains("kwyckr"));
    assert_eq!(message.matches(Sandbox::LOG_LINE).count(), 1, "{message}");
    assert!(output.stdout.is_empty(), "{}", text(&output.stdout));
}

#[test]
fn the_combined_form_refuses_other_commands_production_and_static_preview() {
    let sandbox = Sandbox::new("combined-refusals");
    let build = sandbox
        .combined("build", &["."], &[])
        .output()
        .expect("run yckr");
    let production = sandbox
        .combined("start", &[".", "--production"], &[])
        .output()
        .expect("run yckr");
    let static_preview = sandbox
        .combined("preview", &[".", "--static"], &[])
        .output()
        .expect("run yckr");
    assert_eq!(build.status.code(), Some(2));
    assert!(text(&build.stderr).contains("`--kw --k` applies to start, serve, dev and preview"));
    assert_eq!(production.status.code(), Some(2));
    assert_eq!(static_preview.status.code(), Some(2));
    assert!(!sandbox.file("runs").exists());
}

#[test]
fn combined_test_runs_the_backend_then_the_frontend_and_gives_the_first_failure() {
    let sandbox = Sandbox::new("combined-test");
    let output = sandbox
        .combined(
            "test",
            &["."],
            &[
                ("YCKR_TEST_EXIT_KYCKR", "0"),
                ("YCKR_TEST_EXIT_KWYCKR", "3"),
            ],
        )
        .output()
        .expect("run yckr");
    assert_eq!(output.status.code(), Some(3), "{}", text(&output.stderr));
    assert_eq!(sandbox.text("order"), "kyckr test\nkwyckr test\n");
}

#[test]
fn combined_doctor_runs_both_even_when_the_backend_fails() {
    let sandbox = Sandbox::new("combined-doctor");
    let output = sandbox
        .combined(
            "doctor",
            &["."],
            &[
                ("YCKR_TEST_EXIT_KYCKR", "4"),
                ("YCKR_TEST_EXIT_KWYCKR", "3"),
            ],
        )
        .output()
        .expect("run yckr");
    assert_eq!(output.status.code(), Some(4), "{}", text(&output.stderr));
    assert_eq!(sandbox.text("order"), "kyckr doctor\nkwyckr doctor\n");
}

#[test]
fn a_bare_doctor_runs_the_backend_then_the_frontend_and_gives_the_first_failure() {
    let sandbox = Sandbox::new("bare-doctor");
    let output = sandbox
        .bare(
            &["doctor", "."],
            &[
                ("YCKR_TEST_EXIT_KYCKR", "4"),
                ("YCKR_TEST_EXIT_KWYCKR", "3"),
            ],
        )
        .output()
        .expect("run yckr");
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(4), "{message}");
    assert_eq!(sandbox.text("order"), "kyckr doctor\nkwyckr doctor\n");
    assert!(message.contains("kyckr"), "{message}");
    assert!(message.contains("kwyckr"), "{message}");
}

#[test]
fn a_bare_doctor_passes_when_both_doctors_pass() {
    let sandbox = Sandbox::new("bare-doctor-passes");
    let output = sandbox
        .bare(&["doctor", "."], &[])
        .output()
        .expect("run yckr");
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(sandbox.text("order"), "kyckr doctor\nkwyckr doctor\n");
}

#[test]
fn a_bare_serve_is_still_refused_with_the_usage() {
    let sandbox = Sandbox::new("bare-serve");
    let output = sandbox
        .bare(&["serve", "."], &[])
        .output()
        .expect("run yckr");
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{message}");
    assert!(message.contains("usage: yckr --kw|--k|--b"), "{message}");
    assert!(!sandbox.file("order").exists());
}

#[test]
fn a_product_that_ends_after_the_token_was_written_gives_its_own_code() {
    let sandbox = Sandbox::new("sleep-then-exit");
    let output = sandbox.run("k", "kyckr", "sleep-then-exit");
    assert_eq!(output.status.code(), Some(5), "{}", text(&output.stderr));
    assert_eq!(sandbox.text("order"), "kyckr start\nkyckr token-received\n");
    assert_eq!(sandbox.text("runs").lines().count(), 1);
}

struct ProductProcesses;

impl ProductProcesses {
    const GONE_POLL: Duration = Duration::from_millis(50);

    #[cfg(unix)]
    fn is_running(pid: u32) -> bool {
        Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .expect("/bin/kill -0")
            .success()
    }

    #[cfg(windows)]
    fn is_running(pid: u32) -> bool {
        let output = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
            .output()
            .expect("tasklist");
        String::from_utf8_lossy(&output.stdout).contains(&format!("\"{pid}\""))
    }

    fn is_gone_within(pid: u32, bound: Duration) -> bool {
        let begun = Instant::now();
        while begun.elapsed() < bound {
            if !Self::is_running(pid) {
                return true;
            }
            std::thread::sleep(Self::GONE_POLL);
        }
        !Self::is_running(pid)
    }
}

#[test]
fn text_before_the_hello_is_refused() {
    let sandbox = Sandbox::new("chatty");
    let output = sandbox.run("kw", "kwyckr", "chatty");
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(4), "{message}");
    assert!(
        message.contains("yckr: cannot open the control link: "),
        "{message}"
    );
    assert!(
        sandbox
            .text("answer")
            .contains("\"code\":\"malformed_message\""),
        "{}",
        sandbox.text("answer")
    );
    assert_eq!(sandbox.text("runs").lines().count(), 1);
}

#[test]
fn a_product_with_no_hello_is_stopped_after_the_given_start_limit() {
    let sandbox = Sandbox::new("mute");
    let child = sandbox.start("kw", "kwyckr", "mute", &["--start-limit", "1"]);
    let output = Sandbox::finish(child, Sandbox::WAIT);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{message}");
    assert!(
        message.contains("the product did not say hello on its control link within 1 s"),
        "{message}"
    );
    assert!(message.contains("--start-limit <seconds>"), "{message}");
    assert!(sandbox.file("stdin-closed").exists());
    assert_eq!(sandbox.text("runs").lines().count(), 1);
    assert!(!sandbox.text("runs").contains("--start-limit"));
}

#[test]
fn a_first_start_that_takes_longer_than_ten_seconds_gets_ready() {
    let sandbox = Sandbox::new("slow-first-start");
    let mut command = sandbox.command("kw", "kwyckr", "slow-start-until-release", &[]);
    command.env("YCKR_TEST_START_DELAY_MS", "11000");
    let child = command.spawn().expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let output = sandbox.release(child);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(!message.contains("did not say hello"), "{message}");
}

#[cfg(unix)]
#[test]
fn the_combined_form_gives_the_start_limit_to_the_backend() {
    let sandbox = Sandbox::new("combined-start-limit");
    let child = sandbox
        .combined(
            "serve",
            &[".", "--start-limit=1"],
            &[("YCKR_TEST_MODE_KYCKR", "mute")],
        )
        .spawn()
        .expect("start yckr");
    let output = Sandbox::finish(child, Sandbox::WAIT);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{message}");
    assert!(message.contains("within 1 s"), "{message}");
}

#[test]
fn a_start_limit_that_is_not_a_number_of_seconds_is_refused() {
    let sandbox = Sandbox::new("bad-start-limit");
    let child = sandbox.start("kw", "kwyckr", "serve", &["--start-limit", "soon"]);
    let output = Sandbox::finish(child, Sandbox::WAIT);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{message}");
    assert!(
        message.contains("--start-limit needs a whole number of seconds from 1 to 3600"),
        "{message}"
    );
    assert!(!sandbox.file("runs").exists());
}

#[test]
fn a_killed_launcher_leaves_no_product() {
    let sandbox = Sandbox::new("killed-launcher");
    let mut child = sandbox.start("kw", "kwyckr", "serve-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let pid: u32 = sandbox
        .text("pid-kwyckr")
        .trim()
        .parse()
        .expect("the product's pid");
    child.kill().expect("kill yckr");
    let _ = child.wait();
    assert!(sandbox.wait_for(|sandbox| sandbox.file("stdin-closed").exists()));
    assert!(
        ProductProcesses::is_gone_within(pid, Sandbox::WAIT),
        "the product {pid} is still running"
    );
}

#[cfg(unix)]
#[test]
fn a_stop_sends_shutdown_before_it_closes_standard_input() {
    let sandbox = Sandbox::new("shutdown-first");
    let child = sandbox.start("kw", "kwyckr", "serve", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let output = Sandbox::stop(child);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(sandbox.file("stopped").exists());
    assert!(!sandbox.file("stdin-closed").exists());
}

#[test]
fn a_line_over_the_limit_ends_the_link_once() {
    let sandbox = Sandbox::new("long-line");
    let child = sandbox.start("kw", "kwyckr", "long-line-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("long-line-answered").exists()));
    let output = sandbox.release(child);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert_eq!(
        message
            .matches("yckr: kwyckr: a line is longer than 65536 bytes; the control link is closed")
            .count(),
        1,
        "{message}"
    );
    assert!(sandbox.file("stopped").exists());
}

#[test]
fn a_carriage_return_before_the_newline_is_accepted() {
    let sandbox = Sandbox::new("crlf");
    let child = sandbox.start("kw", "kwyckr", "crlf-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let output = sandbox.release(child);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(
        message.contains("yckr: kwyckr 0.0.0-test (abc1234) ready at 127.0.0.1:41234"),
        "{message}"
    );
}

#[test]
fn no_port_is_opened_for_the_link() {
    let sandbox = Sandbox::new("no-port");
    let child = sandbox.start("kw", "kwyckr", "serve-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let _ = sandbox.release(child);
    let runs = sandbox.text("runs");
    assert!(!runs.contains("127.0.0.1"), "{runs}");
    assert!(runs.contains("--control stdio"), "{runs}");
}

#[test]
fn product_logs_on_standard_error_reach_the_terminal() {
    let sandbox = Sandbox::new("logs");
    let child = sandbox.start("kw", "kwyckr", "serve-until-release", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let output = sandbox.release(child);
    let message = text(&output.stderr);
    let printed = text(&output.stdout);
    assert!(message.contains(Sandbox::LOG_LINE), "{message}");
    assert!(!printed.contains(Sandbox::LOG_LINE), "{printed}");
    assert!(!printed.contains("\"kind\""), "{printed}");
}

#[cfg(unix)]
#[test]
fn a_product_that_ignores_the_stop_is_killed_at_the_deadline_and_said_once() {
    let sandbox = Sandbox::new("ignore-stop");
    let child = sandbox.start("kw", "kwyckr", "ignore-stop", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let pid = sandbox.last_pid("kwyckr");
    let signalled = Instant::now();
    Sandbox::signal(&child, "TERM");
    let output = Sandbox::finish(child, Sandbox::WAIT);
    let took = signalled.elapsed();
    let message = text(&output.stderr);
    let line = "yckr: kwyckr did not stop within 11 s; it was killed";
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(took >= Duration::from_millis(10_900), "{took:?}");
    assert_eq!(message.matches(line).count(), 1, "{message}");
    assert!(ProductProcesses::is_gone_within(
        pid,
        Duration::from_secs(1)
    ));
}

#[cfg(unix)]
#[test]
fn sigterm_stops_both_products_of_the_combined_form() {
    let sandbox = Sandbox::new("combined-sigterm");
    let child = sandbox
        .combined("serve", &["."], &[])
        .spawn()
        .expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready-kwyckr").exists()));
    let backend = sandbox.last_pid("kyckr");
    let frontend = sandbox.last_pid("kwyckr");
    let output = Sandbox::stop(child);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(sandbox.file("stopped-kyckr").exists());
    assert!(sandbox.file("stopped-kwyckr").exists());
    assert!(ProductProcesses::is_gone_within(
        backend,
        Duration::from_secs(1)
    ));
    assert!(ProductProcesses::is_gone_within(
        frontend,
        Duration::from_secs(1)
    ));
}

#[cfg(unix)]
#[test]
fn a_stop_during_the_backend_start_ends_quietly() {
    let sandbox = Sandbox::new("combined-stop-in-start");
    let child = sandbox
        .combined("serve", &["."], &[("YCKR_TEST_MODE_KYCKR", "mute")])
        .spawn()
        .expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.runs_of("kyckr") == 1));
    std::thread::sleep(Duration::from_millis(300));
    let backend = sandbox.last_pid("kyckr");
    Sandbox::signal(&child, "INT");
    let output = Sandbox::finish(child, Sandbox::WAIT);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(!message.contains("did not get ready"), "{message}");
    assert!(!message.contains("did not stop within"), "{message}");
    assert!(!sandbox.text("order").contains("kwyckr"));
    assert!(ProductProcesses::is_gone_within(
        backend,
        Duration::from_secs(1)
    ));
}

#[cfg(unix)]
#[test]
fn a_second_stop_during_the_backend_start_ends_at_once_with_130() {
    let sandbox = Sandbox::new("combined-forced-stop");
    let child = sandbox
        .combined(
            "serve",
            &["."],
            &[
                ("YCKR_TEST_MODE_KYCKR", "slow-start"),
                ("YCKR_TEST_START_DELAY_MS", "300000"),
            ],
        )
        .spawn()
        .expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.runs_of("kyckr") == 1));
    std::thread::sleep(Duration::from_millis(300));
    let backend = sandbox.last_pid("kyckr");
    let output = Sandbox::interrupt_until_it_ends(child);
    assert_eq!(output.status.code(), Some(130), "{}", text(&output.stderr));
    assert!(ProductProcesses::is_gone_within(backend, Sandbox::WAIT));
}

#[cfg(unix)]
#[test]
fn a_killed_launcher_during_the_backend_start_leaves_no_product() {
    let sandbox = Sandbox::new("combined-killed-in-start");
    let mut child = sandbox
        .combined(
            "serve",
            &["."],
            &[
                ("YCKR_TEST_MODE_KYCKR", "slow-start"),
                ("YCKR_TEST_START_DELAY_MS", "1000"),
            ],
        )
        .spawn()
        .expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.runs_of("kyckr") == 1));
    std::thread::sleep(Duration::from_millis(300));
    let backend = sandbox.last_pid("kyckr");
    child.kill().expect("kill yckr");
    let _ = child.wait();
    assert!(
        ProductProcesses::is_gone_within(backend, Sandbox::WAIT),
        "the backend {backend} is still running"
    );
}

#[cfg(unix)]
#[test]
fn a_stop_while_the_restarted_backend_starts_ends_with_0_and_no_product() {
    let sandbox = Sandbox::new("combined-stop-in-restart");
    let child = sandbox
        .combined(
            "serve",
            &["."],
            &[("YCKR_TEST_MODE_KYCKR", "crash-on-restart-mute")],
        )
        .spawn()
        .expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.runs_of("kyckr") == 2));
    std::thread::sleep(Duration::from_millis(300));
    let backend = sandbox.last_pid("kyckr");
    let frontend = sandbox.last_pid("kwyckr");
    Sandbox::signal(&child, "INT");
    let output = Sandbox::finish(child, Sandbox::WAIT);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(ProductProcesses::is_gone_within(
        backend,
        Duration::from_secs(1)
    ));
    assert!(ProductProcesses::is_gone_within(
        frontend,
        Duration::from_secs(1)
    ));
}

#[cfg(unix)]
#[test]
fn a_stop_while_a_restarted_product_starts_ends_with_0() {
    let sandbox = Sandbox::new("stop-in-restarted-start");
    let child = sandbox.start("k", "kyckr", "crash-on-restart-mute", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.runs_of("kyckr") == 2));
    std::thread::sleep(Duration::from_millis(300));
    let backend = sandbox.last_pid("kyckr");
    Sandbox::signal(&child, "INT");
    let output = Sandbox::finish(child, Sandbox::WAIT);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(ProductProcesses::is_gone_within(
        backend,
        Duration::from_secs(1)
    ));
}

#[cfg(unix)]
#[test]
fn a_stop_during_the_restart_wait_ends_with_0() {
    let sandbox = Sandbox::new("stop-in-restart-wait");
    let child = sandbox.start("k", "kyckr", "crash", &[]);
    assert!(sandbox.wait_for(|sandbox| {
        sandbox.text("order").matches("kyckr crash").count() == Sandbox::CRASHES_BEFORE_A_LONG_WAIT
    }));
    std::thread::sleep(Duration::from_millis(100));
    Sandbox::signal(&child, "INT");
    let output = Sandbox::finish(child, Sandbox::WAIT);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        sandbox.runs_of("kyckr"),
        Sandbox::CRASHES_BEFORE_A_LONG_WAIT
    );
}

#[cfg(unix)]
#[test]
fn restarts_that_keep_failing_keep_the_frontend_running() {
    let sandbox = Sandbox::new("combined-backend-keeps-failing");
    let child = sandbox
        .combined(
            "serve",
            &["."],
            &[("YCKR_TEST_MODE_KYCKR", "crash-on-restart-exit-before-ready")],
        )
        .spawn()
        .expect("start yckr");
    assert!(sandbox.wait_for(|sandbox| sandbox.runs_of("kyckr") >= 4));
    let frontend = sandbox.last_pid("kwyckr");
    assert!(ProductProcesses::is_running(frontend));
    assert!(!sandbox.file("stopped-kwyckr").exists());
    let output = Sandbox::stop(child);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(
        message.contains("yckr: kyckr exited (exit 3), retry in 0.5 s"),
        "{message}"
    );
    assert!(
        message.contains("yckr: kyckr exited (exit 5), retry in 1 s"),
        "{message}"
    );
    assert!(
        message.contains("yckr: kyckr exited (exit 5), retry in 2 s"),
        "{message}"
    );
    assert!(sandbox.file("stopped-kwyckr").exists());
    assert_eq!(sandbox.runs_of("kwyckr"), 1);
}

#[test]
fn the_combined_form_refuses_node_env_production() {
    let sandbox = Sandbox::new("combined-node-env");
    let child = sandbox
        .combined("serve", &["."], &[("NODE_ENV", "production")])
        .spawn()
        .expect("start yckr");
    let output = Sandbox::finish(child, Sandbox::WAIT);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{message}");
    assert!(message.contains("NODE_ENV=production"), "{message}");
    assert!(
        message.contains("`--kw --k` is for local runs only"),
        "{message}"
    );
    assert!(!sandbox.file("order").exists());
}
