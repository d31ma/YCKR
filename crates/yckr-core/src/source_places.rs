use crate::source_position::SourcePosition;
use cap_std::ambient_authority;
use cap_std::fs::Dir;
use std::collections::BTreeMap;
use std::path::Path;
use yckr_diagnostics::{Diagnostic, SourceSpan};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SourcePlaces {
    positions: BTreeMap<String, BTreeMap<u64, SourcePosition>>,
}

impl SourcePlaces {
    #[must_use]
    pub fn read(root: &Path, diagnostics: &[Diagnostic]) -> Self {
        let directory = Dir::open_ambient_dir(root, ambient_authority()).ok();
        let positions = Self::offsets(diagnostics)
            .into_iter()
            .map(|(file, offsets)| {
                let found = Self::positions_in(directory.as_ref(), &file, &offsets);
                (file, found)
            })
            .collect();
        Self { positions }
    }

    #[must_use]
    pub fn place(&self, span: &SourceSpan) -> String {
        let position = self
            .positions
            .get(&span.file)
            .and_then(|positions| positions.get(&span.start));
        position.map_or_else(
            || span.file.clone(),
            |position| format!("{}:{position}", span.file),
        )
    }

    #[must_use]
    pub fn names_whole_file(span: &SourceSpan) -> bool {
        let ends = [0, span.file.len() as u64];
        span.start == 0 && ends.contains(&span.end)
    }

    fn offsets(diagnostics: &[Diagnostic]) -> BTreeMap<String, Vec<u64>> {
        let spans = diagnostics.iter().flat_map(|diagnostic| &diagnostic.spans);
        let mut offsets: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        for span in spans.filter(|span| !Self::names_whole_file(span)) {
            offsets
                .entry(span.file.clone())
                .or_default()
                .push(span.start);
        }
        offsets
    }

    fn positions_in(
        directory: Option<&Dir>,
        file: &str,
        offsets: &[u64],
    ) -> BTreeMap<u64, SourcePosition> {
        let source = directory
            .and_then(|directory| directory.read_to_string(file).ok())
            .unwrap_or_default();
        offsets
            .iter()
            .filter_map(|&offset| Self::position(&source, offset).map(|found| (offset, found)))
            .collect()
    }

    fn position(source: &str, offset: u64) -> Option<SourcePosition> {
        let offset = usize::try_from(offset).ok()?;
        (offset < source.len())
            .then(|| SourcePosition::at(source, offset))
            .flatten()
    }
}
