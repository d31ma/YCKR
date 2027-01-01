pub(super) struct LanguageForms;

impl LanguageForms {
    pub(super) fn help(path: &str, help: &str, forms: &[(&str, &str)]) -> String {
        let language = Self::language(path);
        let named = forms
            .iter()
            .find(|(named, _)| *named == language)
            .map_or("", |(_, forms)| forms);
        format!("{help}{named}")
    }

    pub(super) fn language(path: &str) -> &str {
        path.rsplit_once('.').map_or("", |(_, extension)| extension)
    }
}
