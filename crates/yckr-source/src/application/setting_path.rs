pub(super) struct SettingPath;

impl SettingPath {
    const SERVER: &'static str = "yon";
    const LONGEST: usize = 128;

    pub(super) fn written(parents: &[&str], key: &str) -> String {
        let shown = parents
            .iter()
            .skip_while(|parent| **parent == Self::SERVER)
            .copied()
            .chain([key])
            .collect::<Vec<_>>()
            .join(".");
        shown
            .chars()
            .take(Self::LONGEST)
            .flat_map(char::escape_debug)
            .collect()
    }
}
