#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameRefusal {
    Shape,
    Reserved,
}

impl NameRefusal {
    const MAX_NAME_BYTES: usize = 128;
    const RESERVED: [&'static str; 13] = [
        "YON_HOST",
        "YON_HOSTNAME",
        "YON_PORT",
        "YON_ISOLATION",
        "YON_SKIP_BUNDLE",
        "KYCKR_APPLICATION_JSON",
        "KYCKR_RESOURCE_ENDPOINT",
        "KYCKR_RESOURCE_TOKEN",
        "KYCKR_HANDLER_PROTOCOL",
        "YON_JAVASCRIPT_RUNTIME",
        "YON_PYTHON_RUNTIME",
        "YON_RUBY_RUNTIME",
        "YON_SERVER",
    ];
    const RESERVED_PREFIXES: [&'static str; 2] = ["YON_FIRECRACKER_", "YON_SERVER_"];
    const NAME_BYTES: &'static [u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_";

    pub fn of(name: &str) -> Option<Self> {
        let checks = [
            (!Self::is_secret_name(name), Self::Shape),
            (Self::is_reserved_name(name), Self::Reserved),
        ];
        checks
            .into_iter()
            .find(|(refused, _)| *refused)
            .map(|(_, refusal)| refusal)
    }

    pub(super) const fn message(self) -> &'static str {
        Self::messages()[self as usize]
    }

    const fn messages() -> [&'static str; 2] {
        [
            "A secret name must start with an uppercase ASCII letter and contain only uppercase letters, digits and underscores, at most 128 bytes, such as DATABASE_PASSWORD.",
            "A secret name cannot be one of the names yckr --k gives its handler processes.",
        ]
    }

    fn is_secret_name(name: &str) -> bool {
        let starts_with_letter = name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_uppercase());
        let allowed_bytes = name.bytes().all(|byte| Self::NAME_BYTES.contains(&byte));
        let short = name.len() <= Self::MAX_NAME_BYTES;
        [starts_with_letter, short, allowed_bytes] == [true; 3]
    }

    fn is_reserved_name(name: &str) -> bool {
        let prefixed = Self::RESERVED_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix));
        [Self::RESERVED.contains(&name), prefixed].contains(&true)
    }
}
