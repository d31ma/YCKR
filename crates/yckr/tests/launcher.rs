#![cfg(feature = "test-product")]

#[path = "support/engine_cache.rs"]
mod engine_cache;

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use engine_cache::EngineCache;

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    const VERSION: &'static str = EngineCache::VERSION;
    const OTHER_VERSION: &'static str = "0.0.0-other";
    const WAIT: Duration = Duration::from_mins(2);

    fn new(name: &str, engine_body: &str) -> Self {
        let sandbox = Self {
            root: EngineCache::project_root(&format!("launcher-{name}")),
        };
        sandbox.add_version(Self::VERSION, engine_body);
        sandbox
    }

    fn engine_folder_of(&self, version: &str) -> PathBuf {
        EngineCache::folder(&self.root, "kw", version)
    }

    fn engine(&self) -> PathBuf {
        self.engine_folder_of(Self::VERSION)
            .join(EngineCache::engine_file_name("kwyckr"))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn add_version(&self, version: &str, body: &str) {
        self.add_product_version("kw", "kwyckr", version, body);
    }

    fn add_product_version(&self, flag: &str, name: &str, version: &str, behavior: &str) {
        EngineCache::install_version(&self.root, flag, name, version, Some(behavior));
    }

    fn write_pin(&self, folder: &Path, text: &str) {
        fs::create_dir_all(folder).expect("pin folder");
        fs::write(folder.join("yckr.lock"), text).expect("pin file");
    }

    fn command_in(&self, folder: &Path, arguments: &[&str]) -> Command {
        self.command_with_host(folder, arguments, None)
    }

    fn command_with_host(&self, folder: &Path, arguments: &[&str], host: Option<&str>) -> Command {
        fs::create_dir_all(folder).expect("working folder");
        let mut command = Command::new(env!("CARGO_BIN_EXE_yckr"));
        command
            .args(arguments)
            .current_dir(folder)
            .env("SANDBOX", &self.root)
            .env_remove("YCKR_KW_VERSION");
        EngineCache::use_machine_home(&mut command, &self.root, host);
        command
    }

    fn command(&self) -> Command {
        self.command_in(
            &self.root,
            &["--kw", "--kw-version", Self::VERSION, "build"],
        )
    }

    fn run(&self) -> Output {
        self.command().output().expect("run yckr")
    }

    fn run_in(&self, folder: &Path, arguments: &[&str]) -> Output {
        self.command_in(folder, arguments)
            .output()
            .expect("run yckr")
    }

    fn run_with_host(&self, folder: &Path, arguments: &[&str], host: &str) -> Output {
        self.command_with_host(folder, arguments, Some(host))
            .output()
            .expect("run yckr")
    }

    fn write_machine_settings(&self, text: &str) {
        fs::write(self.root.join("home/.yckr/config.json"), text).expect("machine settings");
    }

    fn start(&self) -> Child {
        self.command().spawn().expect("start yckr")
    }

    fn wait_for(&self, path: &Path) -> bool {
        let start = Instant::now();
        while start.elapsed() < Self::WAIT {
            if path.exists() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    fn wait_for_count(&self, prefix: &str, count: usize) -> bool {
        let start = Instant::now();
        while start.elapsed() < Self::WAIT {
            let found = fs::read_dir(&self.root)
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .filter(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
                        .count()
                })
                .unwrap_or(0);
            if found >= count {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    fn ran(&self) -> String {
        fs::read_to_string(self.file("ran"))
            .unwrap_or_default()
            .trim()
            .to_owned()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::write(self.file("release"), "");
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct ReleaseServer {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl ReleaseServer {
    fn start(engine: Vec<u8>, sidecar: String) -> Self {
        Self::start_with_status(engine, sidecar, "200 OK")
    }

    fn start_with_status(engine: Vec<u8>, sidecar: String, status: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a local port");
        let base = format!("http://{}", listener.local_addr().expect("local address"));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                Self::answer(stream, status, &engine, sidecar.as_bytes(), &seen);
            }
        });
        Self { base, requests }
    }

    fn answer(
        mut stream: std::net::TcpStream,
        status: &str,
        engine: &[u8],
        sidecar: &[u8],
        seen: &Mutex<Vec<String>>,
    ) {
        let mut request = Vec::new();
        let mut buffer = [0_u8; 1024];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            let read = stream.read(&mut buffer).unwrap_or(0);
            if read == 0 {
                return;
            }
            request.extend_from_slice(&buffer[..read]);
        }
        let head = String::from_utf8_lossy(&request).into_owned();
        let path = head
            .split_whitespace()
            .nth(1)
            .unwrap_or_default()
            .to_owned();
        let body = if path.ends_with(".sha256") {
            sidecar
        } else {
            engine
        };
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(body);
        seen.lock().expect("request list").push(path);
    }

    fn requested(&self) -> Vec<String> {
        self.requests.lock().expect("request list").clone()
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn pin_sandbox(name: &str) -> Sandbox {
    let sandbox = Sandbox::new(name, "record ran pinned $*");
    sandbox.add_version(Sandbox::OTHER_VERSION, "record ran other $*");
    sandbox
}

#[cfg(unix)]
#[test]
fn the_engine_replaces_the_launcher_process() {
    let sandbox = Sandbox::new("exec", "record pid $$");
    let mut launcher = sandbox.start();
    let launcher_pid = launcher.id();
    let status = launcher.wait().expect("wait for yckr");
    let engine_pid = fs::read_to_string(sandbox.file("pid")).expect("engine pid");
    assert!(status.success());
    assert_eq!(engine_pid.trim(), launcher_pid.to_string());
}

#[test]
fn the_engine_exit_code_reaches_the_caller() {
    let sandbox = Sandbox::new("exit", "exit 7");
    let output = sandbox.run();
    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn the_engine_gets_the_arguments_without_the_product_flag() {
    let sandbox = Sandbox::new("args", "record ran $*");
    let output = sandbox.run();
    assert!(output.status.success());
    assert_eq!(sandbox.ran(), "build");
}

#[test]
fn machine_settings_with_an_unknown_key_are_refused_by_name() {
    let sandbox = Sandbox::new("settings-unknown", "touch ran");
    let mut command = sandbox.command();
    sandbox.write_machine_settings(r#"{"format": 1, "launcher": {"engineCache": "/x"}}"#);
    let output = command.output().expect("run yckr");
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("unknown field `engineCache`"), "{message}");
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn the_old_release_base_variable_has_no_effect() {
    let sandbox = Sandbox::new("old-release-variable", "record ran $*");
    let output = sandbox
        .command()
        .env("YCKR_RELEASE_BASE", "http://127.0.0.1:9")
        .output()
        .expect("run yckr");
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "build");
}

#[test]
fn the_old_cache_variable_has_no_effect() {
    let sandbox = Sandbox::new("old-cache-variable", "record ran $*");
    let output = sandbox
        .command()
        .env("YCKR_CACHE_DIR", sandbox.file("not-the-cache"))
        .output()
        .expect("run yckr");
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "build");
    assert!(!sandbox.file("not-the-cache").exists());
}

#[test]
fn a_changed_engine_file_is_refused_at_start() {
    let sandbox = Sandbox::new("checksum", "touch ran");
    let mut changed = EngineCache::engine_bytes();
    changed.extend_from_slice(b"changed");
    fs::write(sandbox.engine(), changed).expect("change engine");
    let output = sandbox.run();
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        message.contains("does not match its recorded SHA-256"),
        "{message}"
    );
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn two_launchers_of_the_same_version_run_at_the_same_time() {
    let sandbox = Sandbox::new("two", "touch started-$$\nwait release");
    let mut first = sandbox.start();
    let mut second = sandbox.start();
    let both = sandbox.wait_for_count("started-", 2);
    fs::write(sandbox.file("release"), "").expect("release both engines");
    assert!(both);
    assert!(first.wait().expect("first").success());
    assert!(second.wait().expect("second").success());
}

#[test]
fn quiet_hides_the_version_line_and_does_not_reach_the_engine() {
    let sandbox = Sandbox::new("quiet", "record ran $*");
    let root = sandbox.root.clone();
    let output = sandbox.run_in(
        &root,
        &["--kw", "--kw-version", Sandbox::VERSION, "--quiet", "build"],
    );
    assert!(output.status.success());
    assert!(!text(&output.stderr).contains("yckr: running"));
    assert_eq!(sandbox.ran(), "build");
}

#[test]
fn a_short_command_prints_the_version_line_first() {
    let sandbox = Sandbox::new("version-line", "exit 0");
    let output = sandbox.run();
    let message = text(&output.stderr);
    assert!(output.status.success());
    assert!(
        message.starts_with("yckr: running kwyckr 0.0.0-test (sha256 "),
        "{message}"
    );
}

#[test]
fn the_lock_is_free_again_after_the_engine_ends() {
    let sandbox = Sandbox::new("unlock", "append runs run");
    let first = sandbox.run();
    let second = sandbox.run();
    let runs = fs::read_to_string(sandbox.file("runs")).expect("engine runs");
    assert!(first.status.success());
    assert!(second.status.success());
    assert_eq!(runs.lines().count(), 2);
}

#[test]
fn the_lock_is_free_again_after_the_engine_is_killed() {
    let sandbox = Sandbox::new("killed", "touch started\nwait release");
    let mut first = sandbox.start();
    let started = sandbox.wait_for(&sandbox.file("started"));
    first.kill().expect("kill the first engine");
    let _ = first.wait();
    fs::write(sandbox.file("release"), "").expect("release");
    let second = sandbox.run();
    assert!(started);
    assert!(second.status.success(), "{}", text(&second.stderr));
}

#[test]
fn the_version_flag_selects_the_version_and_its_value_does_not_reach_the_engine() {
    let sandbox = pin_sandbox("flag-two-words");
    let output = sandbox.run_in(
        &sandbox.root,
        &["--kw", "--kw-version", Sandbox::VERSION, "build"],
    );
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "pinned build");
}

#[test]
fn the_equals_form_of_the_version_flag_selects_the_version() {
    let sandbox = pin_sandbox("flag-equals");
    let flag = format!("--kw-version={}", Sandbox::OTHER_VERSION);
    let output = sandbox.run_in(&sandbox.root, &["--kw", &flag, "build"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "other build");
}

#[test]
fn a_leading_v_in_the_version_flag_uses_the_same_cache_folder() {
    let sandbox = pin_sandbox("flag-v");
    let flag = format!("--kw-version=v{}", Sandbox::VERSION);
    let output = sandbox.run_in(&sandbox.root, &["--kw", &flag, "build"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "pinned build");
}

#[test]
fn the_version_flag_without_a_value_is_refused() {
    let sandbox = pin_sandbox("flag-empty");
    let output = sandbox.run_in(&sandbox.root, &["--kw", "--kw-version="]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("--kw-version needs a value"), "{message}");
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn latest_is_refused_as_a_version() {
    let sandbox = pin_sandbox("latest");
    let output = sandbox.run_in(&sandbox.root, &["--kw", "--kw-version", "latest", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("\"latest\" is not a version"), "{message}");
}

#[test]
fn a_start_without_a_version_or_a_pin_is_refused_and_names_both_ways() {
    let sandbox = pin_sandbox("no-pin");
    let output = sandbox.run_in(&sandbox.root, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        message.contains("no KWYCKR engine version for this start"),
        "{message}"
    );
    assert!(message.contains("--kw-version <version>"), "{message}");
    assert!(
        message.contains("([engines] kw = \"<version>\")"),
        "{message}"
    );
    assert!(
        message.contains(&sandbox.root.display().to_string()),
        "{message}"
    );
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn a_pin_file_with_a_bad_line_is_refused_with_its_line_number() {
    let sandbox = pin_sandbox("bad-line");
    sandbox.write_pin(
        &sandbox.root,
        "format = \"1\"\n[engines]\nkw = 0.0.0-test\n",
    );
    let output = sandbox.run_in(&sandbox.root, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        message.contains("yckr.lock:3: the value of kw must be one \"quoted\" string"),
        "{message}"
    );
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn a_pin_file_without_the_format_line_is_refused() {
    let sandbox = pin_sandbox("no-format");
    sandbox.write_pin(&sandbox.root, "[engines]\nkw = \"0.0.0-test\"\n");
    let output = sandbox.run_in(&sandbox.root, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        message.contains("yckr.lock:1: the first setting must be format = \"1\""),
        "{message}"
    );
}

#[test]
fn a_pin_file_without_this_product_names_the_file() {
    let sandbox = pin_sandbox("other-product");
    sandbox.write_pin(
        &sandbox.root,
        "format = \"1\"\n[engines]\nb = \"26.47.03\"\n",
    );
    let output = sandbox.run_in(&sandbox.root, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        message.contains("yckr.lock has no kw line in [engines]"),
        "{message}"
    );
}

#[test]
fn a_pinned_version_that_is_cached_starts_without_a_download() {
    let sandbox = pin_sandbox("pinned-cached");
    sandbox.write_pin(
        &sandbox.root,
        "# engines for this project\nformat = \"1\"\n\n[engines]\nkw = \"v0.0.0-test\"\n",
    );
    let output = sandbox.run_in(&sandbox.root, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert!(output.status.success(), "{message}");
    assert!(!message.contains("downloading"), "{message}");
    assert_eq!(sandbox.ran(), "pinned build");
}

#[test]
fn the_pin_file_is_found_from_a_sub_folder_of_the_project() {
    let sandbox = pin_sandbox("pin-above");
    sandbox.write_pin(
        &sandbox.root,
        "format = \"1\"\n[engines]\nkw = \"0.0.0-other\"\n",
    );
    let output = sandbox.run_in(&sandbox.root.join("src/pages"), &["--kw", "build"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "other build");
}

#[test]
fn a_pin_file_above_the_project_root_is_not_used() {
    let sandbox = pin_sandbox("pin-outside");
    sandbox.write_pin(
        &sandbox.root,
        "format = \"1\"\n[engines]\nkw = \"0.0.0-other\"\n",
    );
    let project = sandbox.root.join("project");
    fs::create_dir_all(project.join(".git")).expect("inner project root");
    let output = sandbox.run_in(&project, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        message.contains("no KWYCKR engine version for this start"),
        "{message}"
    );
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn the_version_flag_wins_over_the_pin_file() {
    let sandbox = pin_sandbox("flag-over-pin");
    sandbox.write_pin(
        &sandbox.root,
        "format = \"1\"\n[engines]\nkw = \"0.0.0-other\"\n",
    );
    let output = sandbox.run_in(
        &sandbox.root,
        &["--kw", "--kw-version", Sandbox::VERSION, "build"],
    );
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "pinned build");
}

#[test]
fn a_cached_engine_that_differs_from_the_pinned_checksum_is_refused() {
    let sandbox = pin_sandbox("pinned-mismatch");
    let pin = format!(
        "format = \"1\"\n[engines]\nkw = \"0.0.0-test\"\n[sha256.kw]\n{} = \"{}\"\n",
        EngineCache::platform(),
        "0".repeat(64)
    );
    sandbox.write_pin(&sandbox.root, &pin);
    let output = sandbox.run_in(&sandbox.root, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        message.contains("does not match the SHA-256 in yckr.lock"),
        "{message}"
    );
    assert!(!sandbox.file("ran").exists());
}
fn byckr_sandbox(name: &str) -> Sandbox {
    let sandbox = Sandbox::new(name, "exit 0");
    sandbox.add_product_version("b", "byckr", Sandbox::VERSION, "record ran byckr $*");
    sandbox
}

#[test]
fn the_long_version_flag_reaches_the_engine_without_the_version_value() {
    let sandbox = byckr_sandbox("engine-version-long");
    let output = sandbox.run_in(
        &sandbox.root,
        &["--b", "--b-version", Sandbox::VERSION, "--version"],
    );
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "byckr --version");
}

#[test]
fn the_short_version_flag_reaches_the_engine() {
    let sandbox = byckr_sandbox("engine-version-short");
    let flag = format!("--b-version={}", Sandbox::VERSION);
    let output = sandbox.run_in(&sandbox.root, &["--b", &flag, "-v"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "byckr -v");
}

#[test]
fn yckr_version_without_a_product_prints_the_launcher_version() {
    let sandbox = Sandbox::new("launcher-version", "exit 0");
    let output = sandbox.run_in(&sandbox.root, &["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        format!("yckr {}\n", include_str!("../../../VERSION").trim())
    );
}

#[test]
fn yckr_short_version_without_a_product_prints_the_launcher_version() {
    let sandbox = Sandbox::new("launcher-version-short", "exit 0");
    let output = sandbox.run_in(&sandbox.root, &["-v"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        format!("yckr {}\n", include_str!("../../../VERSION").trim())
    );
}

#[test]
fn yckr_without_a_product_and_other_arguments_shows_the_usage() {
    let sandbox = Sandbox::new("launcher-usage", "exit 0");
    let output = sandbox.run_in(&sandbox.root, &["--version", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("usage: yckr --kw|--k|--b"), "{message}");
}

#[test]
fn a_pinned_version_that_is_not_cached_is_downloaded_and_checked() {
    let sandbox = pin_sandbox("pinned-download");
    let engine = EngineCache::engine_bytes();
    let checksum = EngineCache::sha256(&engine);
    let server = ReleaseServer::start(engine, format!("{checksum}  kwyckr\n"));
    EngineCache::write_behavior(
        &sandbox.engine_folder_of("0.0.0-download"),
        "kwyckr",
        Some("record ran downloaded $*"),
    );
    let pin = format!(
        "format = \"1\"\n[engines]\nkw = \"0.0.0-download\"\n[sha256.kw]\n{} = \"{checksum}\"\n",
        EngineCache::platform()
    );
    sandbox.write_pin(&sandbox.root, &pin);
    let output = sandbox.run_with_host(&sandbox.root, &["--kw", "build"], &server.base);
    let message = text(&output.stderr);
    let requested = server.requested();
    let record = sandbox.engine_folder_of("0.0.0-download").join(format!(
        "{}.sha256",
        EngineCache::engine_file_name("kwyckr")
    ));
    assert!(output.status.success(), "{message}");
    assert!(
        message.contains("kwyckr 0.0.0-download is not in the cache; downloading"),
        "{message}"
    );
    assert_eq!(sandbox.ran(), "downloaded build");
    assert!(
        requested[0].starts_with("/KWYCKR/releases/download/v0.0.0-download/kwyckr-"),
        "{requested:?}"
    );
    assert_eq!(requested.len(), 2, "{requested:?}");
    assert_eq!(fs::read_to_string(record).expect("record").trim(), checksum);
}

#[test]
fn a_download_that_differs_from_the_pinned_checksum_is_not_cached() {
    let sandbox = pin_sandbox("download-mismatch");
    let engine = EngineCache::engine_bytes();
    let checksum = EngineCache::sha256(&engine);
    let server = ReleaseServer::start(engine, format!("{checksum}\n"));
    EngineCache::write_behavior(
        &sandbox.engine_folder_of("0.0.0-download"),
        "kwyckr",
        Some("record ran downloaded $*"),
    );
    let pin = format!(
        "format = \"1\"\n[engines]\nkw = \"0.0.0-download\"\n[sha256.kw]\n{} = \"{}\"\n",
        EngineCache::platform(),
        "f".repeat(64)
    );
    sandbox.write_pin(&sandbox.root, &pin);
    let output = sandbox.run_with_host(&sandbox.root, &["--kw", "build"], &server.base);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        message.contains("SHA-256 mismatch with yckr.lock"),
        "{message}"
    );
    assert!(
        !sandbox
            .engine_folder_of("0.0.0-download")
            .join(EngineCache::engine_file_name("kwyckr"))
            .exists()
    );
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn a_release_without_the_engine_file_says_so_and_caches_nothing() {
    let sandbox = pin_sandbox("missing-asset");
    let server = ReleaseServer::start_with_status(Vec::new(), String::new(), "404 Not Found");
    let pin = format!(
        "format = \"1\"\n[engines]\nkw = \"0.0.0-missing\"\n[sha256.kw]\n{} = \"{}\"\n",
        EngineCache::platform(),
        "b".repeat(64)
    );
    sandbox.write_pin(&sandbox.root, &pin);
    let output = sandbox.run_with_host(&sandbox.root, &["--kw", "build"], &server.base);
    let message = text(&output.stderr);
    let asset = format!(
        "kwyckr-{}{}",
        EngineCache::platform(),
        std::env::consts::EXE_SUFFIX
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        message.contains(&format!(
            "the release {}/KWYCKR/releases/download/v0.0.0-missing has no {asset}, so kwyckr 0.0.0-missing cannot be downloaded for {}",
            server.base,
            EngineCache::platform()
        )),
        "{message}"
    );
    assert_eq!(server.requested().len(), 1, "{:?}", server.requested());
    assert!(
        !sandbox
            .engine_folder_of("0.0.0-missing")
            .join(EngineCache::engine_file_name("kwyckr"))
            .exists()
    );
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn a_pinned_version_that_is_not_cached_and_has_no_network_names_the_release() {
    let sandbox = pin_sandbox("offline");
    let pin = format!(
        "format = \"1\"\n[engines]\nkw = \"0.0.0-offline\"\n[sha256.kw]\n{} = \"{}\"\n",
        EngineCache::platform(),
        "a".repeat(64)
    );
    sandbox.write_pin(&sandbox.root, &pin);
    let output = sandbox.run_with_host(&sandbox.root, &["--kw", "build"], "http://127.0.0.1:9");
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        message
            .contains("engine kwyckr 0.0.0-offline is not in the cache, and the download failed"),
        "{message}"
    );
    assert!(
        message.contains("Release: http://127.0.0.1:9/KWYCKR/releases/download/v0.0.0-offline"),
        "{message}"
    );
}

#[test]
fn an_other_release_host_without_a_pinned_checksum_is_refused() {
    let sandbox = pin_sandbox("host-unpinned");
    let server = ReleaseServer::start(EngineCache::engine_bytes(), "unused\n".to_owned());
    sandbox.write_pin(
        &sandbox.root,
        "format = \"1\"\n[engines]\nkw = \"0.0.0-download\"\n",
    );
    let output = sandbox.run_with_host(&sandbox.root, &["--kw", "build"], &server.base);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("launcher.releaseBase is set"), "{message}");
    assert!(
        message.contains("every start needs a pinned SHA-256"),
        "{message}"
    );
    assert!(
        message.contains("Nothing was started or downloaded"),
        "{message}"
    );
    assert_eq!(server.requested(), Vec::<String>::new());
    assert!(
        !sandbox
            .engine_folder_of("0.0.0-download")
            .join(EngineCache::engine_file_name("kwyckr"))
            .exists()
    );
}

#[test]
fn a_named_version_with_an_other_release_host_is_refused() {
    let sandbox = pin_sandbox("host-flag");
    let server = ReleaseServer::start(EngineCache::engine_bytes(), "unused\n".to_owned());
    let output = sandbox.run_with_host(
        &sandbox.root,
        &["--kw", "--kw-version", "0.0.0-download", "build"],
        &server.base,
    );
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        message.contains("every start needs a pinned SHA-256"),
        "{message}"
    );
    assert_eq!(server.requested(), Vec::<String>::new());
}

#[test]
fn an_other_release_host_without_a_pin_is_refused_even_for_a_cached_version() {
    let sandbox = pin_sandbox("host-cached");
    let output = sandbox.run_with_host(
        &sandbox.root,
        &["--kw", "--kw-version", Sandbox::VERSION, "build"],
        "http://127.0.0.1:9",
    );
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("launcher.releaseBase is set"), "{message}");
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn an_other_release_host_with_a_matching_pin_starts_a_cached_version() {
    let sandbox = pin_sandbox("host-cached-pinned");
    let checksum = EngineCache::sha256(&EngineCache::engine_bytes());
    let pin = format!(
        "format = \"1\"\n[engines]\nkw = \"{}\"\n[sha256.kw]\n{} = \"{checksum}\"\n",
        Sandbox::VERSION,
        EngineCache::platform()
    );
    sandbox.write_pin(&sandbox.root, &pin);
    let output = sandbox.run_with_host(&sandbox.root, &["--kw", "build"], "http://127.0.0.1:9");
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "pinned build");
}

#[test]
fn the_cache_folder_names_the_version_and_the_platform() {
    let sandbox = pin_sandbox("cache-folder");
    let engine = EngineCache::engine_bytes();
    let checksum = EngineCache::sha256(&engine);
    let server = ReleaseServer::start(engine, format!("{checksum}\n"));
    EngineCache::write_behavior(
        &sandbox.engine_folder_of("0.0.0-folder"),
        "kwyckr",
        Some("record ran downloaded $*"),
    );
    let pin = format!(
        "format = \"1\"\n[engines]\nkw = \"0.0.0-folder\"\n[sha256.kw]\n{} = \"{checksum}\"\n",
        EngineCache::platform()
    );
    sandbox.write_pin(&sandbox.root, &pin);
    let output = sandbox.run_with_host(&sandbox.root, &["--kw", "build"], &server.base);
    let folder = sandbox
        .root
        .join("cache")
        .join("kw")
        .join("0.0.0-folder")
        .join(EngineCache::platform());
    assert!(output.status.success(), "{}", text(&output.stderr));
    let engine_name = EngineCache::engine_file_name("kwyckr");
    assert!(folder.join(&engine_name).is_file());
    assert!(folder.join(format!("{engine_name}.sha256")).is_file());
    assert!(folder.join(".lock").is_file());
}

#[test]
fn an_engine_in_the_old_cache_folder_is_not_used() {
    let sandbox = pin_sandbox("old-cache-folder");
    let old_folder = sandbox.root.join("cache").join("kw").join("0.0.0-old");
    fs::create_dir_all(&old_folder).expect("old folder");
    let engine = EngineCache::engine_bytes();
    let engine_name = EngineCache::engine_file_name("kwyckr");
    fs::write(old_folder.join(&engine_name), &engine).expect("old engine");
    EngineCache::make_runnable(&old_folder.join(&engine_name));
    EngineCache::write_behavior(&old_folder, "kwyckr", Some("record ran old $*"));
    fs::write(
        old_folder.join(format!("{engine_name}.sha256")),
        format!("{}\n", EngineCache::sha256(&engine)),
    )
    .expect("old record");
    let pin = format!(
        "format = \"1\"\n[engines]\nkw = \"0.0.0-old\"\n[sha256.kw]\n{} = \"{}\"\n",
        EngineCache::platform(),
        EngineCache::sha256(&engine)
    );
    sandbox.write_pin(&sandbox.root, &pin);
    let output = sandbox.run_with_host(&sandbox.root, &["--kw", "build"], "http://127.0.0.1:9");
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        message.contains("kwyckr 0.0.0-old is not in the cache; downloading"),
        "{message}"
    );
    assert!(!sandbox.file("ran").exists());
}

fn local_build(sandbox: &Sandbox, folder: &str, behavior: &str) -> PathBuf {
    let folder = sandbox.root.join(folder);
    fs::create_dir_all(&folder).expect("local build folder");
    let engine = folder.join(EngineCache::engine_file_name("kwyckr"));
    fs::write(&engine, EngineCache::engine_bytes()).expect("local build");
    EngineCache::make_runnable(&engine);
    EngineCache::write_behavior(&folder, "kwyckr", Some(behavior));
    engine
}

fn local_sandbox(name: &str) -> Sandbox {
    let sandbox = Sandbox::new(name, "record ran cached $*");
    fs::remove_dir_all(sandbox.root.join("cache")).expect("empty cache");
    sandbox
}

#[test]
fn the_path_flag_runs_the_local_build_with_the_other_arguments() {
    let sandbox = local_sandbox("local-run");
    let engine = local_build(&sandbox, "dev builds", "record ran local $*");
    let path = engine.to_string_lossy().into_owned();
    let root = sandbox.root.clone();
    let output = sandbox.run_in(&root, &["--kw", "--kw-path", &path, "bundle", "site"]);
    let message = text(&output.stderr);
    assert!(output.status.success(), "{message}");
    assert_eq!(sandbox.ran(), "local bundle site");
    assert!(
        message.starts_with("yckr: running kwyckr LOCAL build (sha256 "),
        "{message}"
    );
    assert!(message.contains(&path), "{message}");
    assert!(!sandbox.root.join("cache").exists());
}

#[test]
fn the_equals_form_of_the_path_flag_takes_a_relative_path() {
    let sandbox = local_sandbox("local-relative");
    local_build(&sandbox, "dev builds", "record ran local $*");
    let relative = format!(
        "--kw-path=dev builds/{}",
        EngineCache::engine_file_name("kwyckr")
    );
    let root = sandbox.root.clone();
    let output = sandbox.run_in(&root, &["--kw", &relative, "build"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "local build");
}

#[test]
fn the_local_build_exit_code_reaches_the_caller() {
    let sandbox = local_sandbox("local-exit");
    let engine = local_build(&sandbox, "dev", "exit 9");
    let path = engine.to_string_lossy().into_owned();
    let root = sandbox.root.clone();
    let output = sandbox.run_in(&root, &["--kw", "--kw-path", &path, "build"]);
    assert_eq!(output.status.code(), Some(9));
}

#[test]
fn quiet_hides_the_local_build_line() {
    let sandbox = local_sandbox("local-quiet");
    let engine = local_build(&sandbox, "dev", "record ran local $*");
    let path = engine.to_string_lossy().into_owned();
    let root = sandbox.root.clone();
    let output = sandbox.run_in(&root, &["--kw", "--kw-path", &path, "--quiet", "build"]);
    assert!(output.status.success());
    assert!(!text(&output.stderr).contains("yckr: running"));
    assert_eq!(sandbox.ran(), "local build");
}

#[test]
fn a_missing_local_build_is_refused_with_its_code() {
    let sandbox = local_sandbox("local-missing");
    let root = sandbox.root.clone();
    let output = sandbox.run_in(&root, &["--kw", "--kw-path", "no/such/kwyckr", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("YC1801"), "{message}");
    assert!(message.contains("no/such/kwyckr"), "{message}");
    assert_eq!(sandbox.ran(), "");
}

#[test]
fn a_folder_is_refused_as_a_local_build() {
    let sandbox = local_sandbox("local-folder");
    let root = sandbox.root.clone();
    let folder = root.to_string_lossy().into_owned();
    let output = sandbox.run_in(&root, &["--kw", "--kw-path", &folder, "build"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("YC1801"));
}

#[cfg(unix)]
#[test]
fn a_local_build_that_cannot_run_is_refused_with_its_code() {
    use std::os::unix::fs::PermissionsExt;
    let sandbox = local_sandbox("local-mode");
    let engine = local_build(&sandbox, "dev", "record ran local $*");
    fs::set_permissions(&engine, fs::Permissions::from_mode(0o644)).expect("mode");
    let path = engine.to_string_lossy().into_owned();
    let root = sandbox.root.clone();
    let output = sandbox.run_in(&root, &["--kw", "--kw-path", &path, "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("YC1802"), "{message}");
    assert_eq!(sandbox.ran(), "");
}

fn run_with_machine_engine(sandbox: &Sandbox, engine: &Path, arguments: &[&str]) -> Output {
    let root = sandbox.root.clone();
    let mut command = sandbox.command_in(&root, arguments);
    let settings = serde_json::json!({
        "format": 1,
        "launcher": { "engineCacheDir": root.join("cache") },
        "engines": { "kwyckr": engine },
    });
    sandbox.write_machine_settings(&settings.to_string());
    command.output().expect("run yckr")
}

#[test]
fn the_machine_engine_runs_when_no_version_is_given_or_pinned() {
    let sandbox = local_sandbox("machine-engine");
    let engine = local_build(&sandbox, "dev", "record ran local $*");
    let output = run_with_machine_engine(&sandbox, &engine, &["--kw", "bundle", "site"]);
    let message = text(&output.stderr);
    assert!(output.status.success(), "{message}");
    assert_eq!(sandbox.ran(), "local bundle site");
    assert!(
        message.starts_with("yckr: running kwyckr LOCAL build (sha256 "),
        "{message}"
    );
}

#[test]
fn the_machine_engine_runs_when_the_pin_file_does_not_name_the_product() {
    let sandbox = local_sandbox("machine-other-pin");
    let engine = local_build(&sandbox, "dev", "record ran local $*");
    let pin = format!("format = \"1\"\n[engines]\nk = \"{}\"\n", Sandbox::VERSION);
    sandbox.write_pin(&sandbox.root, &pin);
    let output = run_with_machine_engine(&sandbox, &engine, &["--kw", "build"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "local build");
}

#[test]
fn a_pinned_version_wins_over_the_machine_engine() {
    let sandbox = Sandbox::new("machine-pinned", "record ran cached $*");
    let engine = local_build(&sandbox, "dev", "record ran local $*");
    let pin = format!("format = \"1\"\n[engines]\nkw = \"{}\"\n", Sandbox::VERSION);
    sandbox.write_pin(&sandbox.root, &pin);
    let output = run_with_machine_engine(&sandbox, &engine, &["--kw", "build"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "cached build");
}

#[test]
fn a_version_flag_wins_over_the_machine_engine() {
    let sandbox = Sandbox::new("machine-flag", "record ran cached $*");
    let engine = local_build(&sandbox, "dev", "record ran local $*");
    let arguments = ["--kw", "--kw-version", Sandbox::VERSION, "build"];
    let output = run_with_machine_engine(&sandbox, &engine, &arguments);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "cached build");
}

#[test]
fn a_missing_machine_engine_is_refused_with_the_name_of_its_setting() {
    let sandbox = local_sandbox("machine-missing");
    let engine = sandbox.root.join("no engine");
    let output = run_with_machine_engine(&sandbox, &engine, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("YC1801"), "{message}");
    assert!(
        message.contains("engines.kwyckr in ~/.yckr/config.json"),
        "{message}"
    );
    assert!(!message.contains("--kw-path"), "{message}");
}

#[test]
fn a_start_without_a_version_names_the_machine_engine_setting() {
    let sandbox = local_sandbox("machine-help");
    let root = sandbox.root.clone();
    let output = sandbox.run_in(&root, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        message.contains("engines.kwyckr in ~/.yckr/config.json"),
        "{message}"
    );
}

#[test]
fn the_path_flag_and_the_version_flag_together_are_refused() {
    let sandbox = local_sandbox("local-both");
    let engine = local_build(&sandbox, "dev", "record ran local $*");
    let path = engine.to_string_lossy().into_owned();
    let root = sandbox.root.clone();
    let arguments = [
        "--kw",
        "--kw-path",
        &path,
        "--kw-version",
        Sandbox::VERSION,
        "build",
    ];
    let output = sandbox.run_in(&root, &arguments);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("YC1803"), "{message}");
    assert_eq!(sandbox.ran(), "");
}

#[test]
fn the_path_flag_without_a_value_is_refused() {
    let sandbox = local_sandbox("local-empty");
    let root = sandbox.root.clone();
    let output = sandbox.run_in(&root, &["--kw", "build", "--kw-path"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("--kw-path needs a value"));
}

#[test]
fn the_usage_names_the_path_flag() {
    let sandbox = local_sandbox("local-usage");
    let root = sandbox.root.clone();
    let output = sandbox.run_in(&root, &["something"]);
    assert!(text(&output.stderr).contains("--<flag>-path <file>"));
}

#[test]
fn the_help_names_the_engine_settings() {
    let sandbox = local_sandbox("local-help");
    let output = sandbox.run_in(&sandbox.root, &["--help"]);
    let message = text(&output.stderr);
    for expected in [
        "engines.kwyckr",
        "engines.kyckr",
        "engines.byckr",
        "~/.yckr/config.json",
    ] {
        assert!(message.contains(expected), "{expected}: {message}");
    }
}

#[test]
fn both_tools_run_from_local_builds_in_the_combined_form() {
    let sandbox = local_sandbox("local-combined");
    let frontend = local_build(&sandbox, "front", "record ran-kw local $*");
    let backend_folder = sandbox.root.join("back");
    fs::create_dir_all(&backend_folder).expect("backend folder");
    let backend = backend_folder.join(EngineCache::engine_file_name("kyckr"));
    fs::write(&backend, EngineCache::engine_bytes()).expect("backend build");
    EngineCache::make_runnable(&backend);
    EngineCache::write_behavior(&backend_folder, "kyckr", Some("record ran-k local $*"));
    let frontend_path = frontend.to_string_lossy().into_owned();
    let backend_path = backend.to_string_lossy().into_owned();
    let root = sandbox.root.clone();
    let arguments = [
        "--kw",
        "--k",
        "--kw-path",
        &frontend_path,
        "--k-path",
        &backend_path,
        "doctor",
    ];
    let output = sandbox.run_in(&root, &arguments);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let frontend_ran = fs::read_to_string(sandbox.file("ran-kw")).unwrap_or_default();
    let backend_ran = fs::read_to_string(sandbox.file("ran-k")).unwrap_or_default();
    assert_eq!(frontend_ran.trim(), "local doctor");
    assert_eq!(backend_ran.trim(), "local doctor");
}

fn hyckr_sandbox(name: &str) -> Sandbox {
    let sandbox = Sandbox::new(name, "record ran kwyckr $*");
    sandbox.add_product_version("h", "hyckr", Sandbox::VERSION, "record ran hyckr $*");
    sandbox.add_product_version("k", "kyckr", Sandbox::VERSION, "record ran kyckr $*");
    sandbox
}

fn write_computer_pin(sandbox: &Sandbox, text: &str) {
    sandbox.write_pin(&sandbox.root.join("home/.yckr"), text);
}

fn hyckr_pin() -> String {
    format!("format = \"1\"\n[engines]\nh = \"{}\"\n", Sandbox::VERSION)
}

#[test]
fn hyckr_starts_from_a_local_build_in_a_folder_without_a_pin_file() {
    let sandbox = local_sandbox("hyckr-local");
    let engine = local_build(&sandbox, "dev builds", "record ran local $*");
    let path = engine.to_string_lossy().into_owned();
    let output = sandbox.run_in(
        &sandbox.root.join("any folder"),
        &["--h", "--h-path", &path, "--version"],
    );
    let message = text(&output.stderr);
    assert!(output.status.success(), "{message}");
    assert!(
        message.starts_with("yckr: running hyckr LOCAL build (sha256 "),
        "{message}"
    );
    assert_eq!(sandbox.ran(), "local --version");
}

#[test]
fn arguments_after_the_separator_reach_hyckr_unchanged() {
    let sandbox = hyckr_sandbox("hyckr-separator");
    let arguments = [
        "--h",
        "--h-version",
        Sandbox::VERSION,
        "run",
        "claude",
        "--",
        "--quiet",
        "--k",
        "--kw",
        "--h",
        "--h-version",
        "1",
        "--",
    ];
    let output = sandbox.run_in(&sandbox.root, &arguments);
    let message = text(&output.stderr);
    assert!(output.status.success(), "{message}");
    assert!(message.contains("yckr: running hyckr"), "{message}");
    assert_eq!(
        sandbox.ran(),
        "hyckr run claude -- --quiet --k --kw --h --h-version 1 --"
    );
}

#[test]
fn arguments_after_the_separator_reach_another_product_unchanged() {
    let sandbox = hyckr_sandbox("separator-other-product");
    let arguments = [
        "--kw",
        "--kw-version",
        Sandbox::VERSION,
        "build",
        "--",
        "--quiet",
        "--k",
    ];
    let output = sandbox.run_in(&sandbox.root, &arguments);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "kwyckr build -- --quiet --k");
}

#[test]
fn a_product_flag_only_after_the_separator_starts_nothing() {
    let sandbox = hyckr_sandbox("separator-no-product");
    let output = sandbox.run_in(&sandbox.root, &["run", "--", "--h"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("usage: yckr"), "{message}");
    assert_eq!(sandbox.ran(), "");
}

#[test]
fn the_separator_is_not_the_value_of_a_launcher_flag() {
    let sandbox = hyckr_sandbox("separator-value");
    let output = sandbox.run_in(&sandbox.root, &["--h", "--h-version", "--", "run"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("--h-version needs a value"), "{message}");
}

#[test]
fn the_hyckr_version_comes_from_the_pin_file_of_the_computer() {
    let sandbox = hyckr_sandbox("hyckr-computer-pin");
    write_computer_pin(&sandbox, &hyckr_pin());
    let output = sandbox.run_in(&sandbox.root.join("any/folder"), &["--h", "status"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "hyckr status");
}

#[test]
fn the_checksum_in_the_pin_file_of_the_computer_is_checked() {
    let sandbox = hyckr_sandbox("hyckr-computer-checksum");
    let pin = format!(
        "{}[sha256.h]\n{} = \"{}\"\n",
        hyckr_pin(),
        EngineCache::platform(),
        "0".repeat(64)
    );
    write_computer_pin(&sandbox, &pin);
    let output = sandbox.run_in(&sandbox.root, &["--h", "status"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        message.contains("does not match the SHA-256 in yckr.lock"),
        "{message}"
    );
    assert_eq!(sandbox.ran(), "");
}

#[test]
fn hyckr_does_not_read_the_pin_file_of_a_project() {
    let sandbox = hyckr_sandbox("hyckr-project-unread");
    write_computer_pin(&sandbox, &hyckr_pin());
    sandbox.write_pin(&sandbox.root, "not a pin file\n");
    let output = sandbox.run_in(&sandbox.root, &["--h", "status"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(sandbox.ran(), "hyckr status");
}

#[test]
fn hyckr_without_a_version_says_how_to_set_one() {
    let sandbox = hyckr_sandbox("hyckr-no-version");
    let output = sandbox.run_in(&sandbox.root, &["--h", "status"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        message.contains("no HYCKR engine version for this start"),
        "{message}"
    );
    assert!(message.contains("--h-version <version>"), "{message}");
    assert!(
        message.contains("~/.yckr/yckr.lock ([engines] h = \"<version>\")"),
        "{message}"
    );
    let folder = sandbox.root.join("home").join(".yckr");
    assert!(message.contains(&folder.display().to_string()), "{message}");
    assert_eq!(sandbox.ran(), "");
}

#[test]
fn the_hyckr_version_in_a_project_pin_file_is_refused() {
    let sandbox = hyckr_sandbox("hyckr-project-engine");
    sandbox.write_pin(
        &sandbox.root,
        "format = \"1\"\n[engines]\nkw = \"0.0.0-test\"\nh = \"0.0.0-test\"\n",
    );
    let output = sandbox.run_in(&sandbox.root, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("yckr.lock:4: "), "{message}");
    assert!(message.contains("~/.yckr/yckr.lock"), "{message}");
    assert_eq!(sandbox.ran(), "");
}

#[test]
fn the_hyckr_checksums_in_a_project_pin_file_are_refused() {
    let sandbox = hyckr_sandbox("hyckr-project-checksum");
    sandbox.write_pin(
        &sandbox.root,
        "format = \"1\"\n[engines]\nkw = \"0.0.0-test\"\n[sha256.h]\n",
    );
    let output = sandbox.run_in(&sandbox.root, &["--kw", "build"]);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("yckr.lock:4: "), "{message}");
    assert!(message.contains("~/.yckr/yckr.lock"), "{message}");
}

#[test]
fn the_usage_names_the_hyckr_flag() {
    let sandbox = hyckr_sandbox("hyckr-usage");
    let output = sandbox.run_in(&sandbox.root, &["something"]);
    assert!(text(&output.stderr).contains("--kw|--k|--b|--h"));
}
