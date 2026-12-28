use std::env;
use std::fs;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::exit;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

#[path = "engine_script.rs"]
mod engine_script;

use engine_script::EngineScript;

struct TestProduct {
    name: String,
    mode: String,
    sandbox: PathBuf,
    arguments: Vec<String>,
}

impl TestProduct {
    const WRONG_TOKEN: &'static str = "fixture_token_that_is_wrong_000000000000000";
    const DEFAULT_PORT: &'static str = "41234";
    const CONTROL_PIPES: &'static str = "stdio";
    const UNTIL_RELEASE: &'static str = "-until-release";
    const LATER_RUNS: &'static str = "-on-restart-";
    const START_DELAY_VARIABLE: &'static str = "YCKR_TEST_START_DELAY_MS";
    const DEFAULT_START_DELAY_MS: u64 = 2_000;
    const RELEASE_POLL: Duration = Duration::from_millis(50);
    const RELEASE_BOUND: Duration = Duration::from_mins(10);
    const RELEASE_TIMED_OUT: i32 = 98;
    const INPUT_ENDED: i32 = 3;
    const REFUSED: i32 = 4;
    const NOT_PIPES: i32 = 6;
    const LOG_LINE: &'static str = "yckr-test-product: a log line on standard error";
    const PLAIN_TEXT: &'static str = "listening on port 3000";
    const MALFORMED_LINE: &'static str = "a line that the launcher answers with an error";
    const LONG_LINE_ANSWERED_FILE: &'static str = "long-line-answered";
    const UNANSWERED_FILE: &'static str = "unanswered";
    const LONG_LINE_BYTES: usize = 65_537;
    const WRITE_PIECE_BYTES: usize = 4_096;
    #[cfg(windows)]
    const CTRL_BREAK_FILE: &'static str = "ctrl-break";
    #[cfg(windows)]
    const CTRL_BREAK_WAIT: Duration = Duration::from_secs(8);
    #[cfg(windows)]
    const CTRL_BREAK_WAIT_VARIABLE: &'static str = "YCKR_TEST_WAIT_FOR_CTRL_BREAK";

    fn from_environment() -> Self {
        let name = Self::own_name();
        let mode = env::var(format!("YCKR_TEST_MODE_{}", name.to_uppercase()))
            .or_else(|_| env::var("YCKR_TEST_MODE"))
            .unwrap_or_else(|_| String::from("serve"));
        Self {
            name,
            mode,
            sandbox: PathBuf::from(env::var("SANDBOX").unwrap_or_default()),
            arguments: env::args().skip(1).collect(),
        }
    }

    fn own_name() -> String {
        env::args()
            .next()
            .and_then(|path| {
                PathBuf::from(path)
                    .file_stem()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .filter(|name| name == "kwyckr" || name == "kyckr")
            .or_else(|| env::var("YCKR_TEST_NAME").ok())
            .unwrap_or_else(|| String::from("kwyckr"))
    }

    fn run_short_command(&self) {
        let command = self.arguments.first().cloned().unwrap_or_default();
        if command != "test" && command != "doctor" {
            return;
        }
        self.record("order", &format!("{} {command}", self.name));
        let code = env::var(format!("YCKR_TEST_EXIT_{}", self.name.to_uppercase()))
            .ok()
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        exit(code);
    }

    fn record(&self, file: &str, text: &str) {
        let path = self.sandbox.join(file);
        let mut existing = fs::read_to_string(&path).unwrap_or_default();
        existing.push_str(text);
        existing.push('\n');
        let _ = fs::write(path, existing);
    }

    fn value_after(&self, flag: &str) -> Option<String> {
        let index = self
            .arguments
            .iter()
            .position(|argument| argument == flag)?;
        self.arguments.get(index + 1).cloned()
    }

    fn address(&self) -> String {
        let port = self
            .value_after("--port")
            .unwrap_or_else(|| String::from(Self::DEFAULT_PORT));
        format!("127.0.0.1:{port}")
    }

    fn line_end(&self) -> &'static str {
        if self.base_mode() == "crlf" {
            return "\r\n";
        }
        "\n"
    }

    fn send(&self, value: &Value) {
        self.send_text(&value.to_string());
    }

    fn send_text(&self, text: &str) {
        let line = format!("{text}{}", self.line_end());
        let mut output = std::io::stdout().lock();
        for piece in line.as_bytes().chunks(Self::WRITE_PIECE_BYTES) {
            if let Err(error) = output.write_all(piece) {
                eprintln!("yckr-test-product: write failed: {error}");
                return;
            }
        }
        if let Err(error) = output.flush() {
            eprintln!("yckr-test-product: write failed: {error}");
        }
    }

    fn hello(&self, token: &str) -> Value {
        json!({
            "protocol_version": 1, "kind": "hello", "supported_versions": [1],
            "product": { "name": self.name, "version": "0.0.0-test", "commit": "abc1234" },
            "pid": std::process::id(), "token": token
        })
    }

    fn event(state: &str, address: Option<&str>) -> Value {
        let mut event = json!({ "protocol_version": 1, "kind": "event", "state": state });
        if let Some(address) = address {
            event["address"] = json!(address);
        }
        event
    }

    fn status(&self, request_id: &str) -> Value {
        json!({
            "protocol_version": 1, "kind": "response", "request_id": request_id,
            "output": {
                "product": self.name, "version": "0.0.0-test", "state": "serving",
                "since_ms": 10, "address": self.address()
            }
        })
    }

    fn run(&self) {
        self.run_short_command();
        eprintln!("{}", Self::LOG_LINE);
        self.record("runs", &self.arguments.join(" "));
        self.for_this_run().run_after_the_record();
    }

    fn for_this_run(&self) -> Self {
        Self {
            name: self.name.clone(),
            mode: self.mode_for_this_run(),
            sandbox: self.sandbox.clone(),
            arguments: self.arguments.clone(),
        }
    }

    fn mode_for_this_run(&self) -> String {
        let Some((first, later)) = self.mode.split_once(Self::LATER_RUNS) else {
            return self.mode.clone();
        };
        let earlier_runs = self.text_of(&format!("pid-{}", self.name)).lines().count();
        if earlier_runs == 0 {
            return first.to_owned();
        }
        later.to_owned()
    }

    fn text_of(&self, file: &str) -> String {
        fs::read_to_string(self.sandbox.join(file)).unwrap_or_default()
    }

    fn run_after_the_record(&self) {
        self.record("order", &format!("{} start", self.name));
        self.record(
            &format!("pid-{}", self.name),
            &std::process::id().to_string(),
        );
        if self.mode == "exit-before-ready" {
            exit(5);
        }
        if self.mode == "sleep-then-exit" {
            self.exit_after_the_token_arrived();
        }
        let token = Self::read_input_line().unwrap_or_default();
        self.check_secrecy_rules(&token);
        if self.value_after("--control").as_deref() != Some(Self::CONTROL_PIPES) {
            exit(Self::NOT_PIPES);
        }
        if self.mode == "mute" {
            self.wait_for_the_input_to_end();
        }
        if self.base_mode() == "slow-start" {
            Self::wait_before_the_hello();
        }
        self.say_hello(&token);
        let Some(answer) = Self::read_input_line() else {
            self.input_ended();
        };
        self.record("answer", &answer);
        if answer.contains("\"kind\":\"error\"") {
            exit(Self::REFUSED);
        }
        self.after_ready();
    }

    fn wait_before_the_hello() {
        let delay = env::var(Self::START_DELAY_VARIABLE)
            .ok()
            .and_then(|delay| delay.parse().ok())
            .unwrap_or(Self::DEFAULT_START_DELAY_MS);
        thread::sleep(Duration::from_millis(delay));
    }

    fn exit_after_the_token_arrived(&self) {
        thread::sleep(Duration::from_millis(300));
        let token = Self::read_input_line().unwrap_or_default();
        if !token.is_empty() {
            self.record("order", &format!("{} token-received", self.name));
        }
        exit(5);
    }

    fn check_secrecy_rules(&self, token: &str) {
        let in_arguments = self
            .arguments
            .iter()
            .any(|argument| argument.contains(token));
        let in_environment = env::vars().any(|(_, value)| value.contains(token));
        let token_form = token.len() == 43;
        self.record(
            "secrecy",
            &format!(
                "token_form={token_form} arguments={in_arguments} environment={in_environment}"
            ),
        );
    }

    fn read_input_line() -> Option<String> {
        let mut line = String::new();
        let read = std::io::stdin().lock().read_line(&mut line).unwrap_or(0);
        if read == 0 {
            return None;
        }
        Some(line.trim_end().to_owned())
    }

    fn say_hello(&self, token: &str) {
        let _ = fs::write(self.sandbox.join("token-for-test"), token);
        if self.mode == "chatty" {
            self.send_text(Self::PLAIN_TEXT);
        }
        let sent = if self.mode == "wrong-token" {
            Self::WRONG_TOKEN
        } else {
            token
        };
        self.send(&self.hello(sent));
    }

    fn after_ready(&self) {
        self.send(&Self::event("starting", None));
        self.record("order", &format!("{} ready", self.name));
        self.send(&Self::event("ready", Some(&self.address())));
        self.send_text(Self::MALFORMED_LINE);
        self.wait_for_the_error_answer();
        self.record("ready", "");
        self.record(&format!("ready-{}", self.name), "");
        if self.base_mode() == "long-line" {
            self.send_the_long_line();
        }
        self.follow_mode();
    }

    fn send_the_long_line(&self) {
        self.send_text(&"x".repeat(Self::LONG_LINE_BYTES));
        self.wait_for_the_error_answer();
        self.record(Self::LONG_LINE_ANSWERED_FILE, "");
    }

    fn wait_for_the_error_answer(&self) {
        while !self.next_answer_is_an_error() {}
    }

    fn next_answer_is_an_error(&self) -> bool {
        let Some(line) = Self::read_input_line() else {
            self.input_ended();
        };
        let message: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        self.answer(&message);
        message["kind"] == "error"
    }

    fn follow_mode(&self) {
        if self.mode.ends_with(Self::UNTIL_RELEASE) {
            self.stop_when_released();
        }
        match self.base_mode() {
            "crash" => self.crash(),
            "ignore-stop" => Self::ignore_the_stop(),
            "finish" => Self::end_after(Duration::from_millis(300), 0),
            "fail-after-ready" => Self::end_after(Duration::from_millis(300), 9),
            _ => self.serve(),
        }
    }

    fn base_mode(&self) -> &str {
        self.mode
            .strip_suffix(Self::UNTIL_RELEASE)
            .unwrap_or(&self.mode)
    }

    fn crash(&self) {
        thread::sleep(Duration::from_millis(300));
        self.record("order", &format!("{} crash", self.name));
        exit(3);
    }

    fn ignore_the_stop() {
        let begun = std::time::Instant::now();
        while begun.elapsed() < Self::RELEASE_BOUND {
            thread::sleep(Self::RELEASE_POLL);
        }
        exit(Self::RELEASE_TIMED_OUT);
    }

    fn end_after(wait: Duration, code: i32) {
        thread::sleep(wait);
        exit(code);
    }

    fn serve(&self) {
        loop {
            let Some(line) = Self::read_input_line() else {
                self.input_ended();
            };
            let message: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
            self.answer(&message);
        }
    }

    fn wait_for_the_input_to_end(&self) {
        while Self::read_input_line().is_some() {}
        self.input_ended();
    }

    fn input_ended(&self) -> ! {
        self.record("stdin-closed", "");
        exit(Self::INPUT_ENDED);
    }

    fn answer(&self, message: &Value) {
        match message["kind"].as_str() {
            Some("request") => self.answer_status(message),
            Some("shutdown") => self.stop_after_shutdown(),
            _ => {}
        }
    }

    fn answer_status(&self, message: &Value) {
        if self.base_mode() == "silent" {
            self.record(Self::UNANSWERED_FILE, "");
            return;
        }
        let request_id = message["request_id"].as_str().unwrap_or_default();
        self.send(&self.status(request_id));
    }

    fn stop_after_shutdown(&self) {
        #[cfg(windows)]
        self.wait_for_the_ctrl_break_watcher();
        self.stop();
    }

    #[cfg(windows)]
    fn wait_for_the_ctrl_break_watcher(&self) {
        if env::var_os(Self::CTRL_BREAK_WAIT_VARIABLE).is_none() {
            return;
        }
        let file = self.sandbox.join(Self::CTRL_BREAK_FILE);
        let begun = std::time::Instant::now();
        while !file.exists() && begun.elapsed() < Self::CTRL_BREAK_WAIT {
            thread::sleep(Self::RELEASE_POLL);
        }
    }

    fn stop(&self) {
        self.send(&Self::event("stopping", None));
        self.record("stopped", "");
        self.record(&format!("stopped-{}", self.name), "");
        exit(0);
    }

    fn stop_when_released(&self) {
        let product = Self {
            name: self.name.clone(),
            mode: self.mode.clone(),
            sandbox: self.sandbox.clone(),
            arguments: self.arguments.clone(),
        };
        thread::spawn(move || {
            let release = product.sandbox.join("release");
            let begun = std::time::Instant::now();
            while begun.elapsed() < Self::RELEASE_BOUND {
                if release.exists() {
                    product.stop();
                }
                thread::sleep(Self::RELEASE_POLL);
            }
            exit(Self::RELEASE_TIMED_OUT);
        });
    }
}

fn run_engine_script() {
    let Some(script) = env::current_exe()
        .ok()
        .and_then(|program| EngineScript::beside(&program))
    else {
        return;
    };
    let text = fs::read_to_string(script).unwrap_or_default();
    let sandbox = PathBuf::from(env::var("SANDBOX").unwrap_or_default());
    let engine = EngineScript::new(sandbox, env::args().skip(1).collect());
    exit(engine.run(&text));
}

#[cfg(windows)]
fn watch_console_break() {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    let registered = {
        let _entered = runtime.enter();
        tokio::signal::windows::ctrl_break()
    };
    let Ok(mut events) = registered else {
        return;
    };
    let sandbox = PathBuf::from(env::var("SANDBOX").unwrap_or_default());
    thread::spawn(move || {
        runtime.block_on(async move {
            while events.recv().await.is_some() {
                let _ = fs::write(sandbox.join("ctrl-break"), "");
            }
        });
    });
}

fn main() {
    run_engine_script();
    #[cfg(windows)]
    watch_console_break();
    TestProduct::from_environment().run();
}
