use super::method::Method;
use super::words::Words;

pub(super) struct LuaFunctions<'r, 'a> {
    words: &'r Words<'a>,
    methods: Vec<Method>,
}

impl<'r, 'a> LuaFunctions<'r, 'a> {
    const FUNCTION: &'static str = "function";
    const LOCAL: &'static str = "local";
    const ASSIGN: &'static str = "=";
    const MEMBER_MARKS: &'static [&'static str] = &[".", ":"];
    const OPENERS: &'static [&'static str] = &["function", "if", "do", "repeat"];
    const CLOSERS: &'static [&'static str] = &["end", "until"];

    pub(super) fn read(words: &'r Words<'a>) -> Vec<Method> {
        let mut reader = Self {
            words,
            methods: Vec::new(),
        };
        reader.read_all();
        reader.methods
    }

    fn read_all(&mut self) {
        let mut at = 0;
        while at < self.words.len() {
            at = self.read_function(at);
        }
    }

    fn read_function(&mut self, at: usize) -> usize {
        let Some(name_at) = self.name_index(at) else {
            return at + 1;
        };
        let method = self.method(at, name_at);
        let resume = method.body.end + 1;
        self.methods.push(method);
        resume
    }

    fn name_index(&self, at: usize) -> Option<usize> {
        let named = self.words.is_name(at + 1);
        let assigned = self.words.text(at.wrapping_sub(1)) == Self::ASSIGN;
        let name_at = [at.wrapping_sub(2), self.last_name(at + 1)][usize::from(named)];
        let function = self.words.text(at) == Self::FUNCTION;
        (function & (named | assigned)).then_some(name_at)
    }

    fn last_name(&self, first: usize) -> usize {
        (first..self.words.len())
            .step_by(2)
            .find(|&at| !Self::MEMBER_MARKS.contains(&self.words.text(at + 1)))
            .unwrap_or(first)
    }

    fn method(&self, at: usize, name_at: usize) -> Method {
        let name = self.words.text(name_at);
        let local = self.words.text(self.words.line_begin(at)) == Self::LOCAL;
        let parameters = [at + 1, name_at + 1][usize::from(name_at > at)];
        Method {
            name: name.to_owned(),
            head: at,
            public: !(local | name.starts_with('_')),
            body: self.words.after_group(parameters)..self.block_end(at),
            receiver: self.receiver(name_at),
            nested: Vec::new(),
        }
    }

    fn receiver(&self, name_at: usize) -> String {
        let member = Self::MEMBER_MARKS.contains(&self.words.text(name_at.wrapping_sub(1)));
        let owner = [name_at, name_at.wrapping_sub(2)][usize::from(member)];
        self.words.text(owner).to_owned()
    }

    fn block_end(&self, at: usize) -> usize {
        let mut depth = 0_isize;
        (at..self.words.len())
            .find(|&index| {
                depth += self.depth_change(index);
                depth == 0
            })
            .unwrap_or(self.words.len())
    }

    fn depth_change(&self, at: usize) -> isize {
        let text = self.words.text(at);
        isize::from(Self::OPENERS.contains(&text)) - isize::from(Self::CLOSERS.contains(&text))
    }
}
