mod app_image_toolchain;
mod cpp_toolchain;
mod gradle_toolchain;
mod home_toolchain;
mod kotlin_toolchain;
mod machine_cache_settings;
mod machine_engines;
mod machine_handler_settings;
mod machine_launcher_settings;
mod machine_toolchains;
mod swift_toolchain;
mod webview2_toolchain;

use crate::failure::{Failure, diagnostic};
use machine_cache_settings::MachineCacheSettings;
use machine_engines::MachineEngines;
use machine_handler_settings::MachineHandlerSettings;
use machine_launcher_settings::MachineLauncherSettings;
use machine_toolchains::MachineToolchains;
use serde::Deserialize;
use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use url::Url;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MachineConfig {
    format: u32,
    #[serde(default)]
    cache: MachineCacheSettings,
    #[serde(default)]
    launcher: MachineLauncherSettings,
    #[serde(default)]
    toolchains: MachineToolchains,
    #[serde(default)]
    handlers: MachineHandlerSettings,
    #[serde(default)]
    engines: MachineEngines,
}

impl Default for MachineConfig {
    fn default() -> Self {
        Self {
            format: Self::FORMAT,
            cache: MachineCacheSettings::default(),
            launcher: MachineLauncherSettings::default(),
            toolchains: MachineToolchains::default(),
            handlers: MachineHandlerSettings::default(),
            engines: MachineEngines::default(),
        }
    }
}

impl MachineConfig {
    pub const FORMAT: u32 = 1;
    pub const FOLDER_NAME: &'static str = ".yckr";
    pub const FILE_NAME: &'static str = "config.json";
    pub const SHOWN_PATH: &'static str = "~/.yckr/config.json";
    const FAILURE_CODE: u16 = 1504;
    const FIX_HELP: &'static str = "Correct ~/.yckr/config.json (on Windows %USERPROFILE%\\.yckr\\config.json), or remove it to use the defaults. The file accepts only the keys yckr knows, engines accepts only kwyckr, kyckr and byckr with absolute paths, and the file never holds a secret.";
    #[cfg(windows)]
    const HOME_VARIABLE: &'static str = "USERPROFILE";
    #[cfg(not(windows))]
    const HOME_VARIABLE: &'static str = "HOME";

    pub fn load() -> Result<Self, Failure> {
        Self::load_from(Self::home_folder())
    }

    pub fn load_from_home(home: &Path) -> Result<Self, Failure> {
        let path = Self::file_path(home);
        let text = Self::read_text(&path)?;
        let config = Self::parse(text.as_deref(), &path)?;
        config.check_format(&path)?;
        config.check_release_base(&path)?;
        config.check_engine_paths(&path)?;
        Ok(config)
    }

    #[must_use]
    pub fn folder() -> Option<PathBuf> {
        Self::home_folder().map(|home| Path::new(&home).join(Self::FOLDER_NAME))
    }

    #[must_use]
    pub fn file_path(home: &Path) -> PathBuf {
        home.join(Self::FOLDER_NAME).join(Self::FILE_NAME)
    }

    #[must_use]
    pub fn cache_dir(&self) -> Option<&Path> {
        self.cache.dir.as_deref()
    }

    #[must_use]
    pub fn cache_probe_dir(&self) -> Option<&Path> {
        self.cache.probe_dir.as_deref()
    }

    #[must_use]
    pub fn launcher_release_base(&self) -> Option<&str> {
        self.launcher.release_base.as_deref()
    }

    #[must_use]
    pub fn launcher_engine_cache_dir(&self) -> Option<&Path> {
        self.launcher.engine_cache_dir.as_deref()
    }

    #[must_use]
    pub fn teavm_home(&self) -> Option<&Path> {
        self.toolchains.teavm.home.as_deref()
    }

    #[must_use]
    pub fn kotlin_wasm_stdlib(&self) -> Option<&Path> {
        self.toolchains.kotlin.wasm_stdlib.as_deref()
    }

    #[must_use]
    pub fn swift_wasm_compiler(&self) -> Option<&Path> {
        self.toolchains.swift.wasm_compiler.as_deref()
    }

    #[must_use]
    pub fn swift_wasm_sdk(&self) -> Option<&Path> {
        self.toolchains.swift.wasm_sdk.as_deref()
    }

    #[must_use]
    pub fn emsdk_home(&self) -> Option<&Path> {
        self.toolchains.emsdk.home.as_deref()
    }

    #[must_use]
    pub fn cpp_compiler(&self) -> Option<&Path> {
        self.toolchains.cpp.compiler.as_deref()
    }

    #[must_use]
    pub fn webview2_sdk(&self) -> Option<&Path> {
        self.toolchains.webview2.sdk.as_deref()
    }

    #[must_use]
    pub fn appimage_runtime(&self) -> Option<&Path> {
        self.toolchains.appimage.runtime.as_deref()
    }

    #[must_use]
    pub fn java_home(&self) -> Option<&Path> {
        self.toolchains.java.home.as_deref()
    }

    #[must_use]
    pub fn groovy_home(&self) -> Option<&Path> {
        self.toolchains.groovy.home.as_deref()
    }

    #[must_use]
    pub fn gradle_command(&self) -> Option<&str> {
        self.toolchains.gradle.command.as_deref()
    }

    #[must_use]
    pub fn kwyckr_engine(&self) -> Option<&Path> {
        self.engines.kwyckr.as_deref()
    }

    #[must_use]
    pub fn kyckr_engine(&self) -> Option<&Path> {
        self.engines.kyckr.as_deref()
    }

    #[must_use]
    pub fn byckr_engine(&self) -> Option<&Path> {
        self.engines.byckr.as_deref()
    }

    #[must_use]
    pub fn handler_compile_seconds(&self) -> Option<u64> {
        self.handlers.compile_seconds.map(NonZeroU64::get)
    }

    fn home_folder() -> Option<OsString> {
        std::env::var_os(Self::HOME_VARIABLE).filter(|home| !home.is_empty())
    }

    fn load_from(home: Option<OsString>) -> Result<Self, Failure> {
        let Some(home) = home else {
            return Ok(Self::default());
        };
        Self::load_from_home(Path::new(&home))
    }

    fn read_text(path: &Path) -> Result<Option<String>, Failure> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Self::failure(format!(
                "Cannot read the machine settings file {}: {error}",
                path.display()
            ))),
        }
    }

    fn parse(text: Option<&str>, path: &Path) -> Result<Self, Failure> {
        let Some(text) = text else {
            return Ok(Self::default());
        };
        serde_json::from_str(text).map_err(|error| {
            Self::failure(format!(
                "The machine settings file {} is not valid: {error}.",
                path.display()
            ))
        })
    }

    fn check_format(&self, path: &Path) -> Result<(), Failure> {
        if self.format == Self::FORMAT {
            return Ok(());
        }
        Err(Self::failure(format!(
            "The machine settings file {} has format {}, but this yckr reads only format {}.",
            path.display(),
            self.format,
            Self::FORMAT
        )))
    }

    fn check_release_base(&self, path: &Path) -> Result<(), Failure> {
        if !Self::holds_credentials(self.launcher_release_base()) {
            return Ok(());
        }
        Err(Self::failure(format!(
            "launcher.releaseBase in the machine settings file {} holds a user name or a password. {} never holds a secret; remove them from the address.",
            path.display(),
            Self::SHOWN_PATH
        )))
    }

    fn check_engine_paths(&self, path: &Path) -> Result<(), Failure> {
        let Some((name, engine)) = self.engines.first_relative() else {
            return Ok(());
        };
        Err(Self::failure(format!(
            "engines.{name} in the machine settings file {} is the relative path {}. Write the absolute path of the {name} executable.",
            path.display(),
            engine.display()
        )))
    }

    fn holds_credentials(release_base: Option<&str>) -> bool {
        release_base
            .and_then(|base| Url::parse(base).ok())
            .is_some_and(|url| Self::names_a_user(&url))
    }

    fn names_a_user(url: &Url) -> bool {
        !url.username().is_empty() || url.password().is_some()
    }

    fn failure(message: String) -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(Self::FAILURE_CODE),
            message,
            Some(String::from(Self::FIX_HELP)),
            None,
        ))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::MachineConfig;
    use std::fs;
    use std::path::Path;

    const FULL_EXAMPLE: &str = r#"{
        "format": 1,
        "cache": { "dir": "/machine/cache", "probeDir": "/machine/probe" },
        "launcher": {
            "releaseBase": "https://github.com/d31ma",
            "engineCacheDir": "/machine/engines"
        },
        "toolchains": {
            "teavm": { "home": "/tools/teavm" },
            "kotlin": { "wasmStdlib": "/tools/kotlin/stdlib.klib" },
            "swift": { "wasmCompiler": "/tools/swift/swiftc", "wasmSdk": "/tools/swift/sdk" },
            "emsdk": { "home": "/tools/emsdk" },
            "cpp": { "compiler": "/usr/bin/clang++" },
            "webview2": { "sdk": "/tools/webview2" },
            "appimage": { "runtime": "/tools/runtime-aarch64" },
            "java": { "home": "/tools/java" },
            "groovy": { "home": "/tools/groovy" },
            "gradle": { "command": "gradle" }
        },
        "handlers": { "compileSeconds": 240 }
    }"#;

    fn home_with(text: &str) -> tempfile::TempDir {
        let home = tempfile::tempdir().expect("home");
        let folder = home.path().join(".yckr");
        fs::create_dir_all(&folder).expect("settings folder");
        fs::write(folder.join("config.json"), text).expect("settings file");
        home
    }

    fn loaded(text: &str) -> MachineConfig {
        let home = home_with(text);
        MachineConfig::load_from_home(home.path()).expect("loaded")
    }

    fn refusal(text: &str) -> String {
        let home = home_with(text);
        MachineConfig::load_from_home(home.path())
            .expect_err("refused")
            .to_string()
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        let home = tempfile::tempdir().expect("home");
        let config = MachineConfig::load_from_home(home.path()).expect("defaults");
        assert_eq!(config, MachineConfig::default());
        assert_eq!(config.cache_dir(), None);
        assert_eq!(config.launcher_release_base(), None);
        assert_eq!(config.handler_compile_seconds(), None);
    }

    #[test]
    fn no_home_folder_gives_the_defaults() {
        let config = MachineConfig::load_from(None).expect("defaults");
        assert_eq!(config, MachineConfig::default());
    }

    #[test]
    fn the_file_lives_in_the_yckr_folder_of_the_home() {
        assert_eq!(
            MachineConfig::file_path(Path::new("/home/someone")),
            Path::new("/home/someone/.yckr/config.json")
        );
    }

    #[test]
    fn only_the_format_is_needed() {
        assert_eq!(loaded(r#"{"format": 1}"#), MachineConfig::default());
    }

    #[test]
    fn the_cache_and_launcher_keys_are_read() {
        let config = loaded(FULL_EXAMPLE);
        assert_eq!(config.cache_dir(), Some(Path::new("/machine/cache")));
        assert_eq!(config.cache_probe_dir(), Some(Path::new("/machine/probe")));
        assert_eq!(
            config.launcher_release_base(),
            Some("https://github.com/d31ma")
        );
        assert_eq!(
            config.launcher_engine_cache_dir(),
            Some(Path::new("/machine/engines"))
        );
        assert_eq!(config.handler_compile_seconds(), Some(240));
    }

    #[test]
    fn every_toolchain_key_is_read() {
        let config = loaded(FULL_EXAMPLE);
        assert_eq!(config.teavm_home(), Some(Path::new("/tools/teavm")));
        assert_eq!(
            config.kotlin_wasm_stdlib(),
            Some(Path::new("/tools/kotlin/stdlib.klib"))
        );
        assert_eq!(
            config.swift_wasm_compiler(),
            Some(Path::new("/tools/swift/swiftc"))
        );
        assert_eq!(config.swift_wasm_sdk(), Some(Path::new("/tools/swift/sdk")));
        assert_eq!(config.emsdk_home(), Some(Path::new("/tools/emsdk")));
        assert_eq!(config.cpp_compiler(), Some(Path::new("/usr/bin/clang++")));
        assert_eq!(config.webview2_sdk(), Some(Path::new("/tools/webview2")));
        assert_eq!(
            config.appimage_runtime(),
            Some(Path::new("/tools/runtime-aarch64"))
        );
        assert_eq!(config.java_home(), Some(Path::new("/tools/java")));
        assert_eq!(config.groovy_home(), Some(Path::new("/tools/groovy")));
        assert_eq!(config.gradle_command(), Some("gradle"));
    }

    #[test]
    fn an_unknown_top_level_key_is_refused_by_name() {
        let message = refusal(r#"{"format": 1, "caches": {}}"#);
        assert!(message.contains("unknown field `caches`"), "{message}");
        assert!(message.contains("YC1504"), "{message}");
    }

    #[test]
    fn an_unknown_section_key_is_refused_by_name() {
        let message = refusal(r#"{"format": 1, "cache": {"directory": "/x"}}"#);
        assert!(message.contains("unknown field `directory`"), "{message}");
    }

    #[test]
    fn an_unknown_toolchain_is_refused_by_name() {
        let message = refusal(r#"{"format": 1, "toolchains": {"rust": {"home": "/x"}}}"#);
        assert!(message.contains("unknown field `rust`"), "{message}");
    }

    #[test]
    fn a_key_of_another_toolchain_is_refused_by_name() {
        let message = refusal(r#"{"format": 1, "toolchains": {"teavm": {"compiler": "/x"}}}"#);
        assert!(message.contains("unknown field `compiler`"), "{message}");
    }

    #[test]
    fn a_missing_format_is_refused() {
        let message = refusal(r#"{"cache": {"dir": "/x"}}"#);
        assert!(message.contains("missing field `format`"), "{message}");
    }

    #[test]
    fn another_format_is_refused() {
        let message = refusal(r#"{"format": 2}"#);
        assert!(message.contains("has format 2"), "{message}");
    }

    #[test]
    fn zero_compile_seconds_are_refused() {
        let message = refusal(r#"{"format": 1, "handlers": {"compileSeconds": 0}}"#);
        assert!(message.contains("not valid"), "{message}");
    }

    #[test]
    fn negative_compile_seconds_are_refused() {
        let message = refusal(r#"{"format": 1, "handlers": {"compileSeconds": -5}}"#);
        assert!(message.contains("not valid"), "{message}");
    }

    #[test]
    fn text_that_is_not_json_is_refused() {
        let message = refusal("format = 1");
        assert!(message.contains("is not valid"), "{message}");
    }

    #[test]
    fn a_release_base_with_a_password_is_refused_without_showing_it() {
        let message = refusal(
            r#"{"format": 1, "launcher": {"releaseBase": "https://robot:hidden-word@example.com"}}"#,
        );
        assert!(message.contains("user name or a password"), "{message}");
        assert!(!message.contains("hidden-word"), "{message}");
    }

    #[test]
    fn a_release_base_with_only_a_user_name_is_refused() {
        let message =
            refusal(r#"{"format": 1, "launcher": {"releaseBase": "https://robot@example.com"}}"#);
        assert!(message.contains("user name or a password"), "{message}");
    }

    fn engines_file(engines: &serde_json::Value) -> String {
        serde_json::json!({ "format": 1, "engines": engines }).to_string()
    }

    #[test]
    fn every_engine_key_is_read_as_an_absolute_path() {
        let tools = tempfile::tempdir().expect("tools");
        let kwyckr = tools.path().join("kwyckr");
        let kyckr = tools.path().join("kyckr");
        let byckr = tools.path().join("byckr");
        let config = loaded(&engines_file(&serde_json::json!({
            "kwyckr": kwyckr, "kyckr": kyckr, "byckr": byckr
        })));
        assert_eq!(config.kwyckr_engine(), Some(kwyckr.as_path()));
        assert_eq!(config.kyckr_engine(), Some(kyckr.as_path()));
        assert_eq!(config.byckr_engine(), Some(byckr.as_path()));
    }

    #[test]
    fn engines_are_empty_by_default() {
        let config = loaded(r#"{"format": 1, "engines": {}}"#);
        assert_eq!(config, MachineConfig::default());
        assert_eq!(config.kyckr_engine(), None);
    }

    #[test]
    fn a_relative_engine_path_is_refused_with_its_name() {
        let message = refusal(&engines_file(&serde_json::json!({"kyckr": "bin/kyckr"})));
        assert!(message.contains("engines.kyckr"), "{message}");
        assert!(message.contains("relative path bin/kyckr"), "{message}");
        assert!(
            message.contains("absolute path of the kyckr executable"),
            "{message}"
        );
    }

    #[test]
    fn an_unknown_engine_name_is_refused_by_name() {
        let tools = tempfile::tempdir().expect("tools");
        let message = refusal(&engines_file(&serde_json::json!({"ty": tools.path()})));
        assert!(message.contains("unknown field `ty`"), "{message}");
        assert!(message.contains("YC1504"), "{message}");
    }

    #[test]
    fn an_engine_path_that_is_not_text_is_refused() {
        let message = refusal(r#"{"format": 1, "engines": {"byckr": 5}}"#);
        assert!(message.contains("is not valid"), "{message}");
    }

    #[test]
    fn a_settings_path_that_is_a_folder_cannot_be_read() {
        let home = tempfile::tempdir().expect("home");
        fs::create_dir_all(home.path().join(".yckr/config.json")).expect("folder");
        let message = MachineConfig::load_from_home(home.path())
            .expect_err("refused")
            .to_string();
        assert!(message.contains("Cannot read"), "{message}");
    }
}
