use crate::source_word::SourceWord;
use crate::source_words::SourceWords;
use crate::type_owner::TypeOwner;
use crate::type_place::TypePlace;
use std::ops::Range;

pub struct TypePlaceFinder<'a> {
    source: SourceWords<'a>,
    place: &'a TypePlace,
}

impl<'a> TypePlaceFinder<'a> {
    const DECLARING_WORDS: [&'static str; 6] =
        ["class", "struct", "record", "type", "interface", "enum"];
    const DOCUMENTED_TYPE: &'static str = "typedef";

    #[must_use]
    pub fn find(extension: &str, source: &'a str, place: &'a TypePlace) -> Option<Range<usize>> {
        let finder = Self {
            source: SourceWords::read(extension, source),
            place,
        };
        let declarations = finder.declarations();
        let regions = finder.regions(&declarations);
        finder
            .in_regions(&regions, Self::written_word)
            .or_else(|| finder.in_regions(&regions, Self::member_word))
            .or_else(|| declarations.first().copied())
            .map(SourceWord::range)
    }

    fn declarations(&self) -> Vec<SourceWord> {
        match self.place.owner {
            TypeOwner::Unknown => Vec::new(),
            TypeOwner::Method => self.methods(),
            TypeOwner::Model => self.models(),
        }
    }

    fn methods(&self) -> Vec<SourceWord> {
        let mut methods = self.named();
        methods.sort_by_key(|&word| {
            let reached = self.source.byte_before(word) == Some(b'.');
            usize::from(reached) + usize::from(!self.source.is_called(word))
        });
        methods
    }

    fn named(&self) -> Vec<SourceWord> {
        self.source
            .words()
            .iter()
            .copied()
            .filter(|&word| word.code && self.source.text(word) == self.place.name)
            .collect()
    }

    fn models(&self) -> Vec<SourceWord> {
        let declared = self
            .declared()
            .into_iter()
            .find(|&word| self.source.text(word) == self.place.name);
        let named = self.named().into_iter().next();
        declared.or(named).into_iter().collect()
    }

    fn declared(&self) -> Vec<SourceWord> {
        let words = self.source.words();
        let typed = words
            .windows(2)
            .filter(|pair| self.declares(pair[0], pair[1]))
            .map(|pair| pair[1]);
        let mut declared: Vec<SourceWord> = typed.chain(self.documented()).collect();
        declared.sort_by_key(|word| word.start);
        declared
    }

    fn declares(&self, keyword: SourceWord, name: SourceWord) -> bool {
        let marked = keyword.code || self.source.byte_before(keyword) == Some(b'@');
        let spaced = self.source.between(keyword, name).trim().is_empty();
        let known = Self::DECLARING_WORDS.contains(&self.source.text(keyword));
        [marked, spaced, known, keyword.line == name.line] == [true; 4]
    }

    fn documented(&self) -> Vec<SourceWord> {
        let words = self.source.words();
        let lines: Vec<usize> = words
            .iter()
            .filter(|&&word| self.source.text(word) == Self::DOCUMENTED_TYPE)
            .map(|word| word.line)
            .collect();
        words
            .iter()
            .copied()
            .filter(|&word| lines.contains(&word.line) && self.source.text(word) == self.place.name)
            .collect()
    }

    fn regions(&self, declarations: &[SourceWord]) -> Vec<Range<usize>> {
        declarations
            .iter()
            .flat_map(|&declaration| self.regions_of(declaration))
            .collect()
    }

    fn regions_of(&self, declaration: SourceWord) -> Vec<Range<usize>> {
        if self.place.owner == TypeOwner::Model {
            return vec![self.model_region(declaration)];
        }
        vec![
            self.source.signature_lines(declaration),
            self.source.comment_lines_above(declaration.line),
        ]
    }

    fn model_region(&self, model: SourceWord) -> Range<usize> {
        let next = self
            .declared()
            .into_iter()
            .map(|word| word.line)
            .find(|&line| line > model.line);
        model.line..next.unwrap_or(self.source.line_count())
    }

    fn in_regions(
        &self,
        regions: &[Range<usize>],
        word_of: fn(&Self, &[SourceWord]) -> Option<SourceWord>,
    ) -> Option<SourceWord> {
        let search = |code_only: bool| {
            regions
                .iter()
                .flat_map(Clone::clone)
                .find_map(|line| word_of(self, &self.line_words(line, code_only)))
        };
        search(true).or_else(|| search(false))
    }

    fn line_words(&self, line: usize, code_only: bool) -> Vec<SourceWord> {
        self.source
            .words()
            .iter()
            .copied()
            .filter(|word| word.line == line && (word.code || !code_only))
            .collect()
    }

    fn written_word(&self, line: &[SourceWord]) -> Option<SourceWord> {
        let written = self.first_written_word();
        let near = if self.place.member.is_empty() {
            line.first().copied()
        } else {
            self.member_word(line)
        }?;
        line.iter()
            .copied()
            .filter(|&word| word != near || self.place.member.is_empty())
            .filter(|&word| self.source.text(word) == written)
            .min_by_key(|word| word.start.abs_diff(near.start))
    }

    fn member_word(&self, line: &[SourceWord]) -> Option<SourceWord> {
        line.iter()
            .copied()
            .find(|&word| self.source.text(word) == self.place.member)
    }

    fn first_written_word(&self) -> &str {
        self.place
            .written
            .split(|character: char| !character.is_alphanumeric() && character != '_')
            .find(|word| !word.is_empty())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::TypePlaceFinder;
    use crate::type_place::TypePlace;

    fn assert_found(extension: &str, source: &str, place: &TypePlace, before: &str) {
        let expected = source.find(before).map(|at| at + before.len());
        let found = TypePlaceFinder::find(extension, source, place).map(|range| range.start);
        assert_eq!(found, expected, "{extension}: {source}");
    }

    #[test]
    fn a_model_field_is_searched_in_its_own_model_only() {
        let source = "type Cart struct {\n\tItem Order\n}\n\ntype Order struct {\n\tDay Missing\n}\n\ntype Sale struct {\n\tPaid Missing\n}\n";
        let day = TypePlace::model(None, "Order", "Day", "Missing");
        assert_found("go", source, &day, "Day ");
        let inherited = TypePlace::model(None, "Order", "Paid", "Missing");
        assert_found("go", source, &inherited, "}\n\ntype ");
    }

    #[test]
    fn a_documented_model_field_is_found_in_the_comment() {
        let script =
            "/**\n * @typedef {Object} Order\n * @property {Missing} day\n */\nexport {}\n";
        let day = TypePlace::model(None, "Order", "day", "Missing");
        assert_found("js", script, &day, "@property {");
        let lua = "---@class Order\n---@field day Missing\nOrder = {}\n";
        assert_found("lua", lua, &day, "@field day ");
    }

    #[test]
    fn a_type_on_the_line_above_its_field_gives_the_field() {
        let ruby = "class Order\n  # @return [Missing]\n  attr_accessor :day\nend\n";
        let day = TypePlace::model(None, "Order", "day", "Missing");
        assert_found("rb", ruby, &day, "attr_accessor :");
    }

    #[test]
    fn a_method_on_several_lines_is_searched_to_its_last_parenthesis() {
        let source = "class Orders {\n  add(\n    first: string,\n    order: Missing[],\n  ): string {\n    return this.add(order as Missing);\n  }\n}\n";
        let order = TypePlace::method("add", "order", "Missing");
        assert_found("ts", source, &order, "order: ");
        let socket = TypePlace::method("add", "", "");
        assert_found("ts", source, &socket, "class Orders {\n  ");
    }

    #[test]
    fn a_refusal_without_an_owner_has_no_place() {
        let unknown = TypePlace::default();
        assert_eq!(
            TypePlaceFinder::find("ts", "class Orders {}", &unknown),
            None
        );
    }
}
