pub struct PageFileName;

impl PageFileName {
    const STEMS: [&'static str; 2] = ["view", "tac"];
    const OLD_PREFIX: &'static str = "tac.";
    const NEW_PREFIX: &'static str = "view.";
    const VIEW_EXTENSION: &'static str = "html";

    #[must_use]
    pub fn is_stem(stem: &str) -> bool {
        Self::STEMS.contains(&stem)
    }

    #[must_use]
    pub fn extension(name: &str) -> Option<&str> {
        let (stem, extension) = name.split_once('.')?;
        Self::is_stem(stem).then_some(extension)
    }

    #[must_use]
    pub fn is_view(name: &str) -> bool {
        Self::extension(name) == Some(Self::VIEW_EXTENSION)
    }

    #[must_use]
    pub fn new_name(name: &str) -> Option<String> {
        let rest = name.strip_prefix(Self::OLD_PREFIX)?;
        Some(format!("{}{rest}", Self::NEW_PREFIX))
    }
}

#[cfg(test)]
mod tests {
    use super::PageFileName;

    #[test]
    fn both_stems_name_page_files() {
        assert_eq!(PageFileName::extension("view.css"), Some("css"));
        assert_eq!(PageFileName::extension("tac.css"), Some("css"));
        assert_eq!(PageFileName::extension("viewer.css"), None);
        assert!(PageFileName::is_view("view.html"));
        assert!(PageFileName::is_view("tac.html"));
        assert!(!PageFileName::is_view("view.css"));
        assert_eq!(PageFileName::new_name("tac.ts").as_deref(), Some("view.ts"));
        assert_eq!(PageFileName::new_name("view.ts"), None);
    }
}
