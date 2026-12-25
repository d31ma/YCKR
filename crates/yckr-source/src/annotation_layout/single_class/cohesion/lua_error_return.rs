use super::words::Words;

pub(super) struct LuaErrorReturn<'r, 'a> {
    words: &'r Words<'a>,
}

impl<'r, 'a> LuaErrorReturn<'r, 'a> {
    const IF: &'static str = "if";
    const NOT: &'static str = "not";
    const RETURN_ERROR: [&'static str; 4] = ["then", "return", "nil", ","];
    const END: &'static str = "end";

    pub(super) fn new(words: &'r Words<'a>) -> Self {
        Self { words }
    }

    pub(super) fn matches(&self, at: usize) -> bool {
        let checked = at + 1 + usize::from(self.words.text(at + 1) == Self::NOT);
        let returned = checked + 1 + Self::RETURN_ERROR.len();
        (self.words.text(at) == Self::IF)
            & self.words.is_name(checked)
            & self.words.follows(checked + 1, &Self::RETURN_ERROR)
            & self.words.is_name(returned)
            & (self.words.text(returned + 1) == Self::END)
    }
}
