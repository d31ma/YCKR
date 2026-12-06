use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

pub struct EngineCache;

impl EngineCache {
    pub const VERSION: &'static str = "0.0.0-test";
    pub const BEHAVIOR_SUFFIX: &'static str = ".behavior";

    pub fn project_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_nanos())
            .unwrap_or_default();
        let root =
            std::env::temp_dir().join(format!("yckr-{label}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(root.join(".git")).expect("project root mark");
        root
    }

    pub fn install_version(
        root: &Path,
        flag: &str,
        name: &str,
        version: &str,
        behavior: Option<&str>,
    ) -> PathBuf {
        let folder = Self::folder(root, flag, version);
        fs::create_dir_all(&folder).expect("engine folder");
        let bytes = Self::engine_bytes();
        let engine = folder.join(Self::engine_file_name(name));
        fs::write(&engine, &bytes).expect("engine");
        Self::make_runnable(&engine);
        fs::write(
            folder.join(format!("{}.sha256", Self::engine_file_name(name))),
            format!("{}\n", Self::sha256(&bytes)),
        )
        .expect("engine record");
        Self::write_behavior(&folder, name, behavior);
        engine
    }

    pub fn use_machine_home(command: &mut Command, root: &Path, release_base: Option<&str>) {
        let home = root.join("home");
        let folder = home.join(".yckr");
        fs::create_dir_all(&folder).expect("machine settings folder");
        let settings = serde_json::json!({
            "format": 1,
            "launcher": {
                "engineCacheDir": root.join("cache"),
                "releaseBase": release_base,
            },
        });
        fs::write(folder.join("config.json"), settings.to_string()).expect("machine settings");
        command.env("HOME", &home).env("USERPROFILE", &home);
    }

    pub fn folder(root: &Path, flag: &str, version: &str) -> PathBuf {
        root.join("cache")
            .join(flag)
            .join(version)
            .join(Self::platform())
    }

    pub fn write_behavior(folder: &Path, name: &str, behavior: Option<&str>) {
        if let Some(behavior) = behavior {
            fs::create_dir_all(folder).expect("engine folder");
            fs::write(
                folder.join(format!("{name}{}", Self::BEHAVIOR_SUFFIX)),
                behavior,
            )
            .expect("engine behavior");
        }
    }

    pub fn engine_bytes() -> Vec<u8> {
        fs::read(env!("CARGO_BIN_EXE_yckr-test-product")).expect("test product")
    }

    pub fn engine_file_name(name: &str) -> String {
        format!("{name}{}", std::env::consts::EXE_SUFFIX)
    }

    #[cfg(unix)]
    pub fn make_runnable(engine: &Path) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(engine, fs::Permissions::from_mode(0o755)).expect("engine mode");
    }

    #[cfg(not(unix))]
    pub fn make_runnable(_engine: &Path) {}

    pub fn sha256(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    pub fn platform() -> String {
        let arch = match std::env::consts::ARCH {
            "aarch64" => "arm64",
            "x86_64" => "x64",
            other => other,
        };
        format!("{}-{arch}", std::env::consts::OS)
    }
}
