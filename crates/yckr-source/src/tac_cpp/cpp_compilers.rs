use std::path::{Path, PathBuf};
use yckr_core::machine_config::MachineConfig;

pub struct CppCompilers;

impl CppCompilers {
    pub const EMSCRIPTEN_VERSION: &'static str = "6.0.10";
    const DEFAULT_TEST_COMPILER: &'static str = "clang++";

    pub fn test_compiler() -> PathBuf {
        let config = Self::machine_config();
        Self::compiler_from(&config)
    }

    fn machine_config() -> MachineConfig {
        match MachineConfig::load() {
            Ok(config) => config,
            Err(failure) => panic!("{failure}"),
        }
    }

    fn compiler_from(config: &MachineConfig) -> PathBuf {
        config.cpp_compiler().map_or_else(
            || PathBuf::from(Self::DEFAULT_TEST_COMPILER),
            Path::to_path_buf,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::CppCompilers;
    use std::fs;
    use std::path::PathBuf;
    use yckr_core::machine_config::MachineConfig;

    #[test]
    fn the_test_compiler_is_clang_without_machine_settings() {
        assert_eq!(
            CppCompilers::compiler_from(&MachineConfig::default()),
            PathBuf::from("clang++")
        );
    }

    #[test]
    fn the_machine_settings_choose_the_test_compiler() {
        let Ok(home) = tempfile::tempdir() else {
            panic!("no temporary home folder");
        };
        let compiler = home.path().join("bin").join("clang++-20");
        let settings =
            serde_json::json!({"format": 1, "toolchains": {"cpp": {"compiler": compiler}}});
        let written = fs::create_dir_all(home.path().join(MachineConfig::FOLDER_NAME))
            .and_then(|()| fs::write(MachineConfig::file_path(home.path()), settings.to_string()));
        assert!(written.is_ok(), "{written:?}");
        let chosen = MachineConfig::load_from_home(home.path())
            .map(|config| CppCompilers::compiler_from(&config));
        assert_eq!(chosen, Ok(compiler));
    }
}
