use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct EngineScript {
    sandbox: PathBuf,
    arguments: Vec<String>,
}

impl EngineScript {
    pub const BEHAVIOR_SUFFIX: &'static str = ".behavior";
    const WAIT_BOUND: Duration = Duration::from_mins(4);
    const POLL: Duration = Duration::from_millis(20);
    const TIMED_OUT: i32 = 97;
    const UNKNOWN_COMMAND: i32 = 96;

    pub fn new(sandbox: PathBuf, arguments: Vec<String>) -> Self {
        Self { sandbox, arguments }
    }

    pub fn beside(program: &Path) -> Option<PathBuf> {
        let stem = program.file_stem()?.to_string_lossy().into_owned();
        let path = program.with_file_name(format!("{stem}{}", Self::BEHAVIOR_SUFFIX));
        path.is_file().then_some(path)
    }

    pub fn run(&self, script: &str) -> i32 {
        for line in script.lines() {
            if let Some(code) = self.step(line.trim()) {
                return code;
            }
        }
        0
    }

    fn step(&self, line: &str) -> Option<i32> {
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        match command {
            "" => None,
            "record" => self.record(rest, false),
            "append" => self.record(rest, true),
            "touch" => self.touch(rest),
            "wait" => self.wait(rest),
            "exit" => Some(rest.trim().parse().unwrap_or(1)),
            other => {
                eprintln!("engine script: unknown command {other}");
                Some(Self::UNKNOWN_COMMAND)
            }
        }
    }

    fn record(&self, rest: &str, append: bool) -> Option<i32> {
        let (file, text) = rest.split_once(' ').unwrap_or((rest, ""));
        let path = self.path(file);
        let mut content = if append {
            fs::read_to_string(&path).unwrap_or_default()
        } else {
            String::new()
        };
        content.push_str(&self.expand(text));
        content.push('\n');
        let _ = fs::write(path, content);
        None
    }

    fn touch(&self, file: &str) -> Option<i32> {
        let _ = fs::write(self.path(file), "");
        None
    }

    fn wait(&self, file: &str) -> Option<i32> {
        let path = self.path(file);
        let begun = Instant::now();
        while begun.elapsed() < Self::WAIT_BOUND {
            if path.exists() {
                return None;
            }
            std::thread::sleep(Self::POLL);
        }
        eprintln!(
            "engine script: {} did not appear within {} s",
            path.display(),
            Self::WAIT_BOUND.as_secs()
        );
        Some(Self::TIMED_OUT)
    }

    fn path(&self, file: &str) -> PathBuf {
        self.sandbox.join(self.expand(file))
    }

    fn expand(&self, text: &str) -> String {
        text.replace("$*", &self.arguments.join(" "))
            .replace("$$", &std::process::id().to_string())
    }
}
