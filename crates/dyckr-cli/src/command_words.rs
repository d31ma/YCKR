#[derive(Clone, Copy, Debug)]
pub struct CommandWords {
    pub frontend: &'static str,
    pub backend: &'static str,
    pub both: &'static str,
}

impl CommandWords {
    pub const TY: Self = Self {
        frontend: "ty",
        backend: "ty",
        both: "ty",
    };
    pub const YCKR: Self = Self {
        frontend: "yckr --kw",
        backend: "yckr --k",
        both: "yckr --kw --k",
    };
    pub const TWO_COMMAND_FLOW: &'static str = "Development in two terminals:\n  yckr --k serve <root>     the backend; it writes the rendezvous file and waits for a frontend\n  yckr --kw serve <root>    the frontend; it finds the backend through that file\nOr run both with one command: yckr --kw --k serve <root>\n\nProduction: yckr --k serve --production --key-file <file>, then\n            yckr --kw start --backend <url> --key-file <file>";
}
