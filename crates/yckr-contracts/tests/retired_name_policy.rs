use std::fs;
use std::path::{Path, PathBuf};

struct RetiredNamePolicy;

impl RetiredNamePolicy {
    const RETIRED_PARTS: [[&'static str; 2]; 10] = [
        ["d", "yckr"],
        [" yon_", "frames "],
        ["x-tach", "yon-"],
        ["tach", "yon-backend-"],
        ["tach", "yon::"],
        ["namespace tach", "yon"],
        ["_cpp/tach", "yon"],
        ["<tach", "yon/"],
        ["tach", "yonyonroutes"],
        ["tach", "yonbinding"],
    ];
    const SKIPPED_FOLDERS: [&'static str; 4] = ["target", "node_modules", "dist", "graphify-out"];

    fn repository_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .map_or_else(
                || PathBuf::from(env!("CARGO_MANIFEST_DIR")),
                Path::to_path_buf,
            )
    }

    fn retired_names() -> Vec<String> {
        Self::RETIRED_PARTS
            .iter()
            .map(|parts| parts.concat())
            .collect()
    }

    fn holds_retired_name(text: &str, retired: &[String]) -> bool {
        retired.iter().any(|name| text.contains(name.as_str()))
    }

    fn is_skipped(path: &Path) -> bool {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        name.starts_with('.') || Self::SKIPPED_FOLDERS.contains(&name)
    }

    fn files(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut found = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(folder) = pending.pop() {
            for entry in fs::read_dir(&folder)? {
                let path = entry?.path();
                if Self::is_skipped(&path) {
                    continue;
                }
                if path.is_dir() {
                    pending.push(path);
                } else {
                    found.push(path);
                }
            }
        }
        found.sort();
        Ok(found)
    }

    fn offending_files(root: &Path) -> Result<Vec<String>, std::io::Error> {
        let retired = Self::retired_names();
        let mut offending = Vec::new();
        for path in Self::files(root)? {
            let lower_path = path.to_string_lossy().to_lowercase();
            let lower_text = fs::read_to_string(&path).unwrap_or_default().to_lowercase();
            if Self::holds_retired_name(&lower_path, &retired)
                || Self::holds_retired_name(&lower_text, &retired)
            {
                offending.push(path.display().to_string());
            }
        }
        Ok(offending)
    }
}

#[test]
fn the_retired_shared_names_do_not_come_back() -> Result<(), Box<dyn std::error::Error>> {
    let root = RetiredNamePolicy::repository_root();
    let offending = RetiredNamePolicy::offending_files(&root)?;
    assert!(offending.is_empty(), "retired name found in: {offending:?}");
    Ok(())
}
