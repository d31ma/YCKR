pub(super) struct ViewTag<'a> {
    pub(super) name: &'a str,
    pub(super) properties: Vec<(&'a str, &'a str)>,
}

impl<'a> ViewTag<'a> {
    const QUOTES: [char; 2] = ['"', '\''];
    const OPEN: char = '<';
    const CLOSE: char = '>';
    const PROPERTY: char = ':';
    const VALUE: char = '=';

    pub(super) fn read_all(text: &'a str) -> Vec<Self> {
        let mut rest = text;
        std::iter::from_fn(|| {
            let (name, head, after) = Self::next(rest)?;
            rest = after;
            Some(Self::new(name, head))
        })
        .collect()
    }

    fn new(name: &'a str, head: &'a str) -> Self {
        Self {
            name,
            properties: Self::properties(head),
        }
    }

    fn next(text: &'a str) -> Option<(&'a str, &'a str, &'a str)> {
        let (_, opened) = text.split_once(Self::OPEN)?;
        let (name, rest) = opened.split_at(Self::name_length(opened));
        let head_length = [Self::head_length(rest), 0][usize::from(name.is_empty())];
        let (head, after) = rest.split_at(head_length);
        Some((name, head, after))
    }

    fn name_length(text: &str) -> usize {
        text.find(|letter: char| {
            !(letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-')
        })
        .unwrap_or(text.len())
    }

    fn head_length(text: &str) -> usize {
        text.char_indices()
            .scan(None, |quote, (at, letter)| {
                *quote = Self::next_quote(*quote, letter);
                Some((at, letter, *quote))
            })
            .find(|(_, letter, quote)| *letter == Self::CLOSE && quote.is_none())
            .map_or(text.len(), |(at, _, _)| at)
    }

    fn next_quote(quote: Option<char>, letter: char) -> Option<char> {
        match quote {
            None => Some(letter).filter(|mark| Self::QUOTES.contains(mark)),
            Some(open) => Some(open).filter(|mark| *mark != letter),
        }
    }

    fn properties(head: &'a str) -> Vec<(&'a str, &'a str)> {
        let mut rest = head;
        std::iter::from_fn(|| {
            let (before, value, after) = Self::next_value(rest)?;
            rest = after;
            Some((before, value))
        })
        .filter_map(|(before, value)| Some((Self::property_name(before)?, value)))
        .collect()
    }

    fn next_value(text: &'a str) -> Option<(&'a str, &'a str, &'a str)> {
        let start = text.find(Self::QUOTES)?;
        let (before, quoted) = text.split_at(start);
        let quote = quoted.chars().next()?;
        let (value, after) = quoted[quote.len_utf8()..].split_once(quote)?;
        Some((before, value, after))
    }

    fn property_name(before: &'a str) -> Option<&'a str> {
        let named = before.trim_end().strip_suffix(Self::VALUE)?.trim_end();
        named
            .rsplit(char::is_whitespace)
            .next()?
            .strip_prefix(Self::PROPERTY)
    }
}
