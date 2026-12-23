use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum ViewportFit {
    #[default]
    Auto,
    Contain,
    Cover,
}

impl ViewportFit {
    const STANDARD: &'static str = "width=device-width, initial-scale=1";

    pub fn content(self) -> String {
        match self {
            Self::Auto => String::from(Self::STANDARD),
            Self::Contain => format!("{}, viewport-fit=contain", Self::STANDARD),
            Self::Cover => format!("{}, viewport-fit=cover", Self::STANDARD),
        }
    }
}
