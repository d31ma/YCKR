#![allow(clippy::expect_used)]

struct GoContract;

impl GoContract {
    const RUNTIME: &str = include_str!("../src/behavior/polyglot/go_runtime.go");
    const STORAGE: &str = include_str!("../src/behavior/polyglot/go_storage.go");
    const BROWSER_HTTP: &str = include_str!("../src/behavior/polyglot/go_browser_http.go");
    const PROGRAM: &str = include_str!("fixtures/behavior/go_runtime_contract.go");
    const MODULE: &str = "module contract\n\ngo 1.27\n";
    const PACKAGE: &str = "package main\n";
    const PASSED: &str = "go behavior runtime contracts passed";

    fn usable() -> bool {
        let available = std::process::Command::new("go")
            .arg("version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        let required = cfg!(unix) && std::env::var_os("CI").is_some();
        assert!(
            available || !required,
            "go is required for the Go behavior tests in CI"
        );
        if !available {
            yckr_core::tool_skip::ToolSkip::report("go");
        }
        available
    }

    fn runtime() -> String {
        let mut text = String::from(Self::RUNTIME);
        for part in [Self::STORAGE, Self::BROWSER_HTTP] {
            text.push_str(part.strip_prefix(Self::PACKAGE).unwrap_or(part));
        }
        text
    }
}

#[test]
fn go_behavior_runtime_contracts_execute_with_owned_processes() {
    if !GoContract::usable() {
        return;
    }
    let root = tempfile::tempdir().expect("contract directory");
    std::fs::write(root.path().join("go.mod"), GoContract::MODULE).expect("module file");
    std::fs::write(root.path().join("runtime.go"), GoContract::runtime()).expect("runtime file");
    std::fs::write(root.path().join("contract.go"), GoContract::PROGRAM).expect("contract file");
    let output = std::process::Command::new("go")
        .args(["run", "."])
        .current_dir(root.path())
        .env("GOTOOLCHAIN", "local")
        .env("GOPROXY", "off")
        .env("GOWORK", "off")
        .env("GOFLAGS", "")
        .output()
        .expect("go run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains(GoContract::PASSED), "{stdout}");
}
