#[derive(Clone)]
pub enum Json {
    Null,
    Text(String),
    Map(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, _name: &str) -> &Json {
        &Json::Null
    }

    pub fn write(&self) -> String {
        match self {
            Self::Null => String::from("null"),
            Self::Text(text) => format!("\"{text}\""),
            Self::Map(entries) => Self::write_entries(entries),
        }
    }

    fn write_entries(entries: &[(String, Json)]) -> String {
        let written: Vec<String> = entries
            .iter()
            .map(|(name, value)| format!("\"{name}\":{}", value.write()))
            .collect();
        format!("{{{}}}", written.join(","))
    }
}

pub trait YonRead: Sized {
    fn read(value: &Json) -> Self;
}

impl YonRead for String {
    fn read(value: &Json) -> Self {
        value.write()
    }
}

impl From<String> for Json {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl<T: Into<Json>> From<Option<T>> for Json {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

fn main() {
    println!("{}", Json::from(Handler::POST()).write());
}
