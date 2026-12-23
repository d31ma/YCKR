pub(super) struct PythonImport {
    pub(super) start: usize,
    pub(super) text: String,
    pub(super) at_file_level: bool,
}

impl PythonImport {
    const IMPORT: &'static str = "import ";
    const FROM: &'static str = "from ";
    const NAMES: &'static str = " import";
    const RENAME: &'static str = " as ";

    pub(super) fn read_all(code: &str) -> Vec<Self> {
        let mut offset = 0;
        let mut found = Vec::new();
        for line in code.split_inclusive('\n') {
            found.extend(Self::read(code, offset, line));
            offset += line.len();
        }
        found
    }

    fn read(code: &str, offset: usize, line: &str) -> Vec<Self> {
        let indent = line.len() - line.trim_start().len();
        let start = offset + indent;
        let statement = Self::statement(&code[start..]);
        let mut at = start;
        let mut found = Vec::new();
        for part in statement.split(';') {
            let text = part.trim();
            if Self::is_import(text) {
                found.push(Self {
                    start: at + (part.len() - part.trim_start().len()),
                    text: Self::on_one_line(text),
                    at_file_level: indent == 0,
                });
            }
            at += part.len() + 1;
        }
        found
    }

    fn statement(code: &str) -> &str {
        let line = code.lines().next().unwrap_or("");
        let opens = line.starts_with(Self::FROM) && line.contains('(') && !line.contains(')');
        let end = code
            .find(')')
            .filter(|_| opens)
            .map_or(line.len(), |at| at + 1);
        &code[..end]
    }

    fn is_import(text: &str) -> bool {
        text.starts_with(Self::IMPORT)
            || (text.starts_with(Self::FROM) && text.contains(Self::NAMES))
    }

    fn on_one_line(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub(super) fn modules(&self) -> Vec<&str> {
        self.source_module()
            .map_or_else(|| Self::plain_names(self.imported()), |module| vec![module])
    }

    pub(super) fn names(&self) -> Vec<&str> {
        self.source_module()
            .map(|_| Self::plain_names(self.imported()))
            .unwrap_or_default()
    }

    pub(super) fn is_renamed(&self) -> bool {
        self.imported().contains(Self::RENAME)
    }

    pub(super) fn bindings(&self) -> Vec<(String, String)> {
        Self::parts(self.imported())
            .into_iter()
            .map(|part| self.binding(part))
            .collect()
    }

    fn binding(&self, part: &str) -> (String, String) {
        let (name, renamed) = part
            .split_once(Self::RENAME)
            .map_or((part, None), |(name, renamed)| (name, Some(renamed)));
        let from = self.source_module();
        let own = renamed.is_none() && from.is_none();
        let kept = if own { Self::first_part(name) } else { name };
        let origin = from.map_or_else(|| kept.to_owned(), |module| format!("{module}.{name}"));
        (renamed.unwrap_or(kept).to_owned(), origin)
    }

    fn first_part(name: &str) -> &str {
        name.split('.').next().unwrap_or(name)
    }

    fn source_module(&self) -> Option<&str> {
        let rest = self.text.strip_prefix(Self::FROM)?;
        rest.split(Self::NAMES).next().map(str::trim)
    }

    fn imported(&self) -> &str {
        let after = self
            .text
            .strip_prefix(Self::IMPORT)
            .or_else(|| self.text.split_once(Self::NAMES).map(|(_, names)| names));
        after.unwrap_or("").trim().trim_matches(['(', ')'])
    }

    fn plain_names(imported: &str) -> Vec<&str> {
        Self::parts(imported)
            .into_iter()
            .map(|part| part.split(Self::RENAME).next().unwrap_or(part))
            .collect()
    }

    fn parts(imported: &str) -> Vec<&str> {
        imported
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect()
    }
}
