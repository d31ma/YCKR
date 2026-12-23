use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use yckr_contracts::CONTRACTS;

struct RepositoryPolicy;

impl RepositoryPolicy {
    const SCHEMA_FILE: &'static str = "schema.json";
    const OLD_TITLE_WORDS: [&'static str; 2] = ["tachyon", "yon"];

    fn repository_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .map_or_else(
                || PathBuf::from(env!("CARGO_MANIFEST_DIR")),
                Path::to_path_buf,
            )
    }

    fn schema_files(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut found = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(folder) = pending.pop() {
            for entry in fs::read_dir(&folder)? {
                let path = entry?.path();
                if path.is_dir() {
                    pending.push(path);
                } else if path.file_name().and_then(|name| name.to_str()) == Some(Self::SCHEMA_FILE)
                {
                    found.push(path);
                }
            }
        }
        found.sort();
        Ok(found)
    }

    fn title(schema: &Path) -> Result<String, Box<dyn std::error::Error>> {
        let document: serde_json::Value = serde_json::from_str(&fs::read_to_string(schema)?)?;
        Ok(document["title"].as_str().unwrap_or_default().to_owned())
    }

    fn holds_old_word(title: &str) -> bool {
        title
            .to_lowercase()
            .split_whitespace()
            .any(|word| Self::OLD_TITLE_WORDS.contains(&word))
    }

    fn contract_name(schema: &Path) -> Option<&str> {
        schema
            .ancestors()
            .nth(2)
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
    }
}

#[test]
fn schema_directories_and_registry_cannot_drift() -> Result<(), Box<dyn std::error::Error>> {
    let root = RepositoryPolicy::repository_root();
    let schemas = RepositoryPolicy::schema_files(&root.join("api"))?;
    let on_disk = schemas
        .iter()
        .filter_map(|path| RepositoryPolicy::contract_name(path))
        .collect::<BTreeSet<_>>();
    let registered = CONTRACTS
        .iter()
        .map(|contract| contract.name)
        .collect::<BTreeSet<_>>();
    assert_eq!(on_disk, registered);
    Ok(())
}

#[test]
fn no_schema_title_holds_an_old_product_name() -> Result<(), Box<dyn std::error::Error>> {
    let root = RepositoryPolicy::repository_root();
    let mut schemas = RepositoryPolicy::schema_files(&root.join("api"))?;
    schemas.extend(RepositoryPolicy::schema_files(
        &root.join("crates/yckr-contracts/api"),
    )?);
    let titles = schemas
        .iter()
        .map(|schema| RepositoryPolicy::title(schema))
        .collect::<Result<Vec<_>, _>>()?;
    let old = titles
        .iter()
        .filter(|title| RepositoryPolicy::holds_old_word(title))
        .collect::<Vec<_>>();
    assert!(old.is_empty(), "old product name in: {old:?}");
    Ok(())
}
