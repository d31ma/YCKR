use std::fs;
use std::path::{Path, PathBuf};

use crate::engine_checksum::EngineChecksum;

pub struct LocalBuild;

impl LocalBuild {
    pub const VERSION: &'static str = "LOCAL build";
    const MISSING: &'static str = "YC1801";
    const NOT_RUNNABLE: &'static str = "YC1802";
    const BOTH_FLAGS: &'static str = "YC1803";

    pub fn refuse_both(
        flag: &str,
        path: Option<&str>,
        version: Option<&str>,
    ) -> Result<(), String> {
        if path.is_some() && version.is_some() {
            return Err(format!(
                "{}: --{flag}-path and --{flag}-version cannot be used together; --{flag}-path runs a local build, --{flag}-version a released one",
                Self::BOTH_FLAGS
            ));
        }
        Ok(())
    }

    pub fn checked(flag: &str, raw: &str) -> Result<PathBuf, String> {
        let binary = std::path::absolute(raw)
            .map_err(|error| format!("{}: --{flag}-path {raw}: {error}", Self::MISSING))?;
        Self::require_file(flag, raw, &binary)?;
        Self::require_runnable(flag, &binary)?;
        Ok(binary)
    }

    pub fn checksum(binary: &Path) -> Result<String, String> {
        let bytes = fs::read(binary).map_err(|error| format!("{}: {error}", binary.display()))?;
        Ok(EngineChecksum::of_bytes(&bytes))
    }

    fn require_file(flag: &str, raw: &str, binary: &Path) -> Result<(), String> {
        if binary.is_file() {
            return Ok(());
        }
        Err(format!(
            "{}: --{flag}-path {raw} is not a file ({}); give the path of a built engine file",
            Self::MISSING,
            binary.display()
        ))
    }

    #[cfg(unix)]
    fn require_runnable(flag: &str, binary: &Path) -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(binary)
            .map_err(|error| format!("{}: {error}", binary.display()))?
            .permissions()
            .mode();
        if mode & 0o111 != 0 {
            return Ok(());
        }
        Err(format!(
            "{}: --{flag}-path {} is not executable; run chmod +x on it",
            Self::NOT_RUNNABLE,
            binary.display()
        ))
    }

    #[cfg(not(unix))]
    fn require_runnable(_flag: &str, _binary: &Path) -> Result<(), String> {
        Ok(())
    }
}
