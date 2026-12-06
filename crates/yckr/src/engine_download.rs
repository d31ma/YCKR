use std::env;
use std::fs;
use std::path::Path;

use yckr_core::machine_config::MachineConfig;

use crate::engine_checksum::EngineChecksum;
use crate::engine_name::EngineName;

pub struct EngineDownload<'a> {
    pub repo: &'a str,
    pub flag: &'a str,
    pub engine: &'a str,
    pub version: &'a str,
    pub asset: &'a str,
    pub pinned_checksum: Option<&'a str>,
    pub release_base: Option<&'a str>,
}

impl EngineDownload<'_> {
    const RELEASE_HOST: &'static str = "https://github.com/d31ma";
    const HOST_SETTING: &'static str = "launcher.releaseBase";
    const TAG_PREFIX: &'static str = "v";
    const NOT_FOUND: u16 = 404;

    pub fn install(&self, binary: &Path, partial: &Path) -> Result<(), String> {
        let release = self.release_url()?;
        let url = format!("{release}/{}", self.asset);
        eprintln!(
            "yckr: {} {} is not in the cache; downloading {url}",
            self.engine, self.version
        );
        let body = self.fetch(&url, &release)?;
        let sidecar = self.fetch(&format!("{url}.sha256"), &release)?;
        let actual = EngineChecksum::of_bytes(&body);
        self.check(&String::from_utf8_lossy(&sidecar), &actual)?;
        Self::store(binary, partial, &body, &actual)
    }

    fn release_url(&self) -> Result<String, String> {
        let host = self.release_host()?;
        Ok(Self::release_url_for(&host, self.repo, self.version))
    }

    #[must_use]
    pub fn release_url_for(host: &str, repo: &str, version: &str) -> String {
        format!(
            "{host}/{repo}/releases/download/{}{version}",
            Self::TAG_PREFIX
        )
    }

    pub fn require_pin_for_other_host(
        flag: &str,
        engine: &str,
        pinned_checksum: Option<&str>,
        release_base: Option<&str>,
    ) -> Result<(), String> {
        let other_host = release_base.unwrap_or_default();
        if other_host.is_empty() || pinned_checksum.is_some() {
            return Ok(());
        }
        let platform = EngineName::platform(env::consts::OS, env::consts::ARCH);
        Err(format!(
            "{} is set in {} ({other_host}), but yckr.lock gives no SHA-256 for {engine} on {platform}. With another release host, every start needs a pinned SHA-256: add [sha256.{flag}] {platform} = \"<64 hex digits>\" to yckr.lock, or remove {} from {}. Nothing was started or downloaded",
            Self::HOST_SETTING,
            MachineConfig::SHOWN_PATH,
            Self::HOST_SETTING,
            MachineConfig::SHOWN_PATH
        ))
    }

    fn release_host(&self) -> Result<String, String> {
        Self::require_pin_for_other_host(
            self.flag,
            self.engine,
            self.pinned_checksum,
            self.release_base,
        )?;
        let other_host = self.release_base.unwrap_or_default();
        if other_host.is_empty() {
            return Ok(Self::RELEASE_HOST.to_owned());
        }
        Ok(other_host.trim_end_matches('/').to_owned())
    }

    fn fetch(&self, url: &str, release: &str) -> Result<Vec<u8>, String> {
        let response = ureq::get(url)
            .call()
            .map_err(|error| self.download_failure(release, url, &error))?;
        response
            .into_body()
            .read_to_vec()
            .map_err(|error| self.not_cached(release, &error.to_string()))
    }

    fn download_failure(&self, release: &str, url: &str, error: &ureq::Error) -> String {
        if matches!(error, ureq::Error::StatusCode(Self::NOT_FOUND)) {
            return self.missing_file(release, url);
        }
        self.not_cached(release, &error.to_string())
    }

    fn missing_file(&self, release: &str, url: &str) -> String {
        let file = url.rsplit('/').next().unwrap_or(url);
        format!(
            "the release {release} has no {file}, so {} {} cannot be downloaded for {}. Nothing was cached; name a version that has a {} build for this platform",
            self.engine,
            self.version,
            EngineName::platform(env::consts::OS, env::consts::ARCH),
            self.engine
        )
    }

    fn not_cached(&self, release: &str, error: &str) -> String {
        format!(
            "engine {} {} is not in the cache, and the download failed ({error}). Release: {release}. Connect to the network and run again, or name a version that is in the cache",
            self.engine, self.version
        )
    }

    fn check(&self, sidecar: &str, actual: &str) -> Result<(), String> {
        let released = sidecar.split_whitespace().next().unwrap_or_default();
        if released != actual {
            return Err(format!(
                "{}: SHA-256 mismatch with the release's {}.sha256 (expected {released}, got {actual}); nothing was cached",
                self.asset, self.asset
            ));
        }
        match self.pinned_checksum {
            Some(pinned) if pinned != actual => Err(format!(
                "{}: SHA-256 mismatch with yckr.lock (pinned {pinned}, got {actual}); nothing was cached",
                self.asset
            )),
            _ => Ok(()),
        }
    }

    fn store(binary: &Path, partial: &Path, body: &[u8], actual: &str) -> Result<(), String> {
        fs::write(partial, body).map_err(|error| format!("{}: {error}", partial.display()))?;
        Self::make_runnable(partial);
        fs::rename(partial, binary).map_err(|error| format!("{}: {error}", binary.display()))?;
        let record = EngineChecksum::record_path(binary);
        fs::write(&record, format!("{actual}\n"))
            .map_err(|error| format!("{}: {error}", record.display()))
    }

    #[cfg(unix)]
    fn make_runnable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    }

    #[cfg(not(unix))]
    fn make_runnable(_path: &Path) {}
}

#[cfg(test)]
mod tests {
    use super::EngineDownload;
    use crate::engine_version::EngineVersion;

    const HOST: &str = "https://github.com/d31ma";

    #[test]
    fn the_release_url_names_the_v_tag() {
        assert_eq!(
            EngineDownload::release_url_for(HOST, "KWYCKR", "26.49.1"),
            "https://github.com/d31ma/KWYCKR/releases/download/v26.49.1"
        );
    }

    #[test]
    fn a_version_given_with_a_v_gets_one_v_in_the_url() {
        let version = EngineVersion::normalize("v26.49.1").expect("version");
        assert_eq!(
            EngineDownload::release_url_for(HOST, "BYCKR", &version),
            "https://github.com/d31ma/BYCKR/releases/download/v26.49.1"
        );
    }
}
