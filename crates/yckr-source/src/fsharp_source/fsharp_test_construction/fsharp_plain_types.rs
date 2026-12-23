pub(super) struct FsharpPlainTypes {
    names: Vec<String>,
    closed: bool,
}

impl FsharpPlainTypes {
    const STARTS: [&'static str; 2] = ["type ", "and "];
    const EMPTY_CONSTRUCTOR: &'static str = "() =";
    const ATTRIBUTE: &'static str = "[<";
    const CLOSED: [&'static str; 3] = ["AbstractClass", "Test(", "TestSetup"];

    pub(super) fn names(contents: &str) -> Vec<String> {
        let mut found = Self {
            names: Vec::new(),
            closed: false,
        };
        contents
            .lines()
            .filter(|line| !line.starts_with(char::is_whitespace))
            .filter(|line| ![line.is_empty(), line.starts_with("//")].contains(&true))
            .for_each(|line| found.read(line));
        found.names
    }

    fn read(&mut self, line: &str) {
        if line.starts_with(Self::ATTRIBUTE) {
            self.closed |= Self::CLOSED.iter().any(|word| line.contains(word));
            return;
        }
        let closed = std::mem::take(&mut self.closed);
        self.names
            .extend(Self::plain_name(line).filter(|_| !closed));
    }

    fn plain_name(line: &str) -> Option<String> {
        let name = Self::STARTS
            .iter()
            .find_map(|start| line.strip_prefix(start))?
            .trim_end()
            .strip_suffix(Self::EMPTY_CONSTRUCTOR)?
            .trim();
        yckr_core::identifier::identifier(name).then(|| name.to_owned())
    }
}
