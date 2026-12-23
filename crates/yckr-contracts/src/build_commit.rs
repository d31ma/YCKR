use std::path::Path;
use std::process::Command;

pub struct BuildCommit;

impl BuildCommit {
    pub const VARIABLE: &'static str = "PRODUCT_COMMIT";
    const SHORT_LENGTH: &'static str = "--short=12";
    const HEAD_LOG: &'static str = "logs/HEAD";

    #[must_use]
    pub fn cargo_lines(repository: &Path) -> Vec<String> {
        let commit = Self::git(repository, &["rev-parse", Self::SHORT_LENGTH, "HEAD"]);
        let head_log = Self::git(repository, &["rev-parse", "--git-path", Self::HEAD_LOG]);
        let watched = head_log
            .map(|path| repository.join(path))
            .filter(|path| path.is_file());
        Self::lines(commit.as_deref(), watched.as_deref())
    }

    #[must_use]
    pub fn version_text(commit: Option<&str>) -> String {
        commit.filter(|commit| !commit.is_empty()).map_or_else(
            || crate::PRODUCT_VERSION.to_owned(),
            |commit| format!("{} ({commit})", crate::PRODUCT_VERSION),
        )
    }

    fn lines(commit: Option<&str>, watched: Option<&Path>) -> Vec<String> {
        let variable = commit.map(|commit| format!("cargo:rustc-env={}={commit}", Self::VARIABLE));
        let trigger = watched.map(|path| format!("cargo:rerun-if-changed={}", path.display()));
        variable.into_iter().chain(trigger).collect()
    }

    fn git(repository: &Path, arguments: &[&str]) -> Option<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(repository)
            .args(arguments)
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::BuildCommit;
    use std::path::Path;

    #[test]
    fn a_version_text_names_the_commit_of_the_build() {
        let version = crate::PRODUCT_VERSION;
        let named = BuildCommit::version_text(Some("568872b55926"));
        assert_eq!(named, format!("{version} (568872b55926)"));
        assert_eq!(BuildCommit::version_text(None), version);
        assert_eq!(BuildCommit::version_text(Some("")), version);
    }

    #[test]
    fn a_build_script_gets_the_commit_and_the_file_to_watch() {
        assert_eq!(
            BuildCommit::lines(Some("568872b55926"), Some(Path::new("logs/HEAD"))),
            [
                "cargo:rustc-env=PRODUCT_COMMIT=568872b55926",
                "cargo:rerun-if-changed=logs/HEAD",
            ]
        );
    }

    #[test]
    fn a_folder_without_a_repository_gives_no_commit() {
        let missing = Path::new("a-folder-that-does-not-exist");
        assert!(BuildCommit::cargo_lines(missing).is_empty());
    }
}
