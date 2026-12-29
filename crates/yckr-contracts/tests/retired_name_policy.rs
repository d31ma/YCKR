use std::fs::{self, DirEntry};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;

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
    const READERS: usize = 32;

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

    fn is_folder(entry: &DirEntry) -> Result<bool, io::Error> {
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Ok(entry.path().is_dir());
        }
        Ok(kind.is_dir())
    }

    fn files(root: &Path) -> Result<Vec<PathBuf>, io::Error> {
        let mut found = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(folder) = pending.pop() {
            for entry in fs::read_dir(&folder)? {
                let entry = entry?;
                let path = entry.path();
                if Self::is_skipped(&path) {
                    continue;
                }
                if Self::is_folder(&entry)? {
                    pending.push(path);
                } else {
                    found.push(path);
                }
            }
        }
        found.sort();
        Ok(found)
    }

    fn offending_files(root: &Path) -> Result<Vec<String>, io::Error> {
        let retired = Self::retired_names();
        let files = Self::files(root)?;
        let share = files.len().div_ceil(Self::READERS).max(1);
        let offending = thread::scope(|scope| {
            let readers: Vec<_> = files
                .chunks(share)
                .map(|part| scope.spawn(|| Self::offending_in(part, &retired)))
                .collect();
            readers
                .into_iter()
                .flat_map(|reader| reader.join().expect("a reader"))
                .collect()
        });
        Ok(offending)
    }

    fn offending_in(files: &[PathBuf], retired: &[String]) -> Vec<String> {
        files
            .iter()
            .filter(|path| Self::is_offending(path, retired))
            .map(|path| path.display().to_string())
            .collect()
    }

    fn is_offending(path: &Path, retired: &[String]) -> bool {
        let lower_path = path.to_string_lossy().to_lowercase();
        if Self::holds_retired_name(&lower_path, retired) {
            return true;
        }
        let lower_text = fs::read_to_string(path).unwrap_or_default().to_lowercase();
        Self::holds_retired_name(&lower_text, retired)
    }
}

#[test]
fn the_retired_shared_names_do_not_come_back() -> Result<(), Box<dyn std::error::Error>> {
    let root = RetiredNamePolicy::repository_root();
    let offending = RetiredNamePolicy::offending_files(&root)?;
    assert!(offending.is_empty(), "retired name found in: {offending:?}");
    Ok(())
}

#[test]
fn every_file_with_a_retired_name_is_found() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("retired-name-policy");
    let folder = root.join("inner");
    fs::create_dir_all(&folder)?;
    let retired = RetiredNamePolicy::RETIRED_PARTS[0].concat();
    let mut expected = Vec::new();
    for number in 100..140 {
        let path = folder.join(format!("{number}.txt"));
        let text = if number % 7 == 0 {
            retired.as_str()
        } else {
            ""
        };
        fs::write(&path, text)?;
        if number % 7 == 0 {
            expected.push(path.display().to_string());
        }
    }
    let named = root.join(format!("{retired}.txt"));
    fs::write(&named, "")?;
    expected.insert(0, named.display().to_string());
    let offending = RetiredNamePolicy::offending_files(&root)?;
    fs::remove_dir_all(&root)?;
    assert_eq!(offending, expected);
    Ok(())
}
