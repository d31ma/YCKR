use std::time::Duration;
use yckr_core::failure::Failure;

pub struct BackendReady;

impl BackendReady {
    pub const PREFIX: &'static str = "yckr-backend-ready ";
    pub const FAILED_PREFIX: &'static str = "yckr-backend-failed ";
    pub const STOP_PREFIX: &'static str = "yckr-backend-stop ";

    #[must_use]
    pub fn line(port: u16) -> String {
        format!("{}{port}", Self::PREFIX)
    }

    #[must_use]
    pub fn stop_line(grace: Duration) -> String {
        format!("{}{}", Self::STOP_PREFIX, grace.as_millis())
    }

    #[must_use]
    pub fn stop_grace(line: &str) -> Option<Duration> {
        let millis = line.trim_end().strip_prefix(Self::STOP_PREFIX)?;
        millis.parse::<u64>().ok().map(Duration::from_millis)
    }

    #[must_use]
    pub fn failed_line(failure: &Failure) -> String {
        let report = serde_json::to_string(&failure.report()).unwrap_or_default();
        format!("{}{report}", Self::FAILED_PREFIX)
    }

    #[must_use]
    pub fn failure(line: &[u8]) -> Option<Failure> {
        let text = std::str::from_utf8(line).ok()?;
        let report = text.trim_end().strip_prefix(Self::FAILED_PREFIX)?;
        let report: yckr_diagnostics::DiagnosticReport = serde_json::from_str(report).ok()?;
        let found = !report.diagnostics.is_empty();
        found.then(|| Failure::new(report.diagnostics))
    }

    #[must_use]
    pub fn port(line: &[u8]) -> Option<u16> {
        let text = std::str::from_utf8(line).ok()?;
        let number = text.trim_end().strip_prefix(Self::PREFIX)?;
        number.parse::<u16>().ok().filter(|port| *port != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::BackendReady;
    use yckr_core::failure::Failure;
    use yckr_core::failure::diagnostic;

    #[test]
    fn a_stop_line_carries_the_grace_in_milliseconds_and_nothing_else_reads_as_one() {
        let line = BackendReady::stop_line(std::time::Duration::from_millis(1_250));
        assert_eq!(line, "yckr-backend-stop 1250");
        assert_eq!(
            BackendReady::stop_grace(&format!("{line}\n")),
            Some(std::time::Duration::from_millis(1_250))
        );
        assert_eq!(BackendReady::stop_grace("yckr-backend-stop soon"), None);
        assert_eq!(BackendReady::stop_grace("yckr-backend-ready 4321"), None);
    }

    #[test]
    fn a_failure_line_carries_the_same_failure_and_nothing_else_reads_as_one() {
        let failure = Failure::new(vec![
            diagnostic(
                Failure::yckr_code(2101),
                "Handler does not compile.",
                Some(String::from("Fix it.")),
                None,
            ),
            diagnostic(Failure::yckr_code(2102), "Second problem.", None, None),
        ]);
        let line = BackendReady::failed_line(&failure);
        assert!(line.starts_with("yckr-backend-failed {"), "{line}");
        assert!(!line.contains('\n'), "{line}");
        let read = BackendReady::failure(format!("{line}\n").as_bytes());
        assert_eq!(read, Some(failure));
        assert_eq!(
            BackendReady::failure(b"yckr-backend-failed not json\n"),
            None
        );
        assert_eq!(
            BackendReady::failure(
                b"yckr-backend-failed {\"contract_version\":2,\"diagnostics\":[]}\n"
            ),
            None
        );
        assert_eq!(BackendReady::failure(b"yckr-backend-ready 4321\n"), None);
        assert_eq!(BackendReady::port(line.as_bytes()), None);
    }

    #[test]
    fn the_ready_line_carries_the_port_and_nothing_else_reads_as_one() {
        assert_eq!(BackendReady::line(4321), "yckr-backend-ready 4321");
        assert_eq!(
            BackendReady::port(b"yckr-backend-ready 4321\n"),
            Some(4321)
        );
        assert_eq!(BackendReady::port(b"yckr-backend-ready 0\n"), None);
        assert_eq!(BackendReady::port(b"yckr-backend-ready soon\n"), None);
        assert_eq!(
            BackendReady::port(b"Tachyon server ready at http://127.0.0.1:8080/\n"),
            None
        );
    }
}
