use crate::DiagnosticCode;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Product {
    Kwyckr,
    Kyckr,
    Yckr,
    Byckr,
    Hyckr,
}

impl Product {
    pub const ALL: [Self; 5] = [
        Self::Kwyckr,
        Self::Kyckr,
        Self::Yckr,
        Self::Byckr,
        Self::Hyckr,
    ];
    const PREFIXES: [&'static str; 5] = ["KW", "KY", "YC", "BY", "HY"];

    #[must_use]
    pub const fn prefix(self) -> &'static str {
        Self::PREFIXES[self as usize]
    }

    #[must_use]
    pub const fn code(self, number: u16) -> Option<DiagnosticCode> {
        DiagnosticCode::of(self, number)
    }

    pub(crate) fn from_prefix(prefix: &[u8]) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|product| product.has_prefix(prefix))
    }

    fn has_prefix(self, prefix: &[u8]) -> bool {
        self.prefix().as_bytes() == prefix
    }
}
