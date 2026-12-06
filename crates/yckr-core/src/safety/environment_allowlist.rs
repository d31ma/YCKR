use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EnvironmentAllowlist {
    names: BTreeSet<String>,
    prefixes: BTreeSet<String>,
}

impl EnvironmentAllowlist {
    const WILDCARD: char = '*';
    const EVERYTHING: &'static str = "*";
    const RESERVED_NAMES: [&'static str; 5] = [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "NO_PROXY",
        "NODE_USE_ENV_PROXY",
    ];
    const HANDLER_CHANNEL_PREFIX: &'static str = "YON_";

    pub fn parse(entries: &[&str]) -> Result<Self, String> {
        let mut allowlist = Self::default();
        entries.iter().try_for_each(|entry| allowlist.add(entry))?;
        Ok(allowlist)
    }

    pub const fn names(&self) -> &BTreeSet<String> {
        &self.names
    }

    pub const fn prefixes(&self) -> &BTreeSet<String> {
        &self.prefixes
    }

    pub fn is_name(text: &str) -> bool {
        let starts_well = text.bytes().next().is_some_and(Self::starts_name);
        let continues_well = text.bytes().all(Self::continues_name);
        [starts_well, continues_well] == [true, true]
    }

    pub fn is_reserved(name: &str) -> bool {
        let name = name.to_ascii_uppercase();
        let proxy = Self::RESERVED_NAMES.contains(&name.as_str());
        let channel = name.starts_with(Self::HANDLER_CHANNEL_PREFIX);
        [proxy, channel].contains(&true)
    }

    fn add(&mut self, entry: &str) -> Result<(), String> {
        let prefix = entry.strip_suffix(Self::WILDCARD);
        let refusal = prefix.map_or_else(
            || Self::name_refusal(entry),
            |prefix| Self::prefix_refusal(entry, prefix),
        );
        refusal.map_or(Ok(()), Err)?;
        let kept = prefix.map_or(&mut self.names, |_| &mut self.prefixes);
        kept.insert(prefix.unwrap_or(entry).to_owned());
        Ok(())
    }

    fn name_refusal(entry: &str) -> Option<String> {
        Self::refusal(entry, Self::is_name(entry), Self::is_reserved(entry))
    }

    fn prefix_refusal(entry: &str, prefix: &str) -> Option<String> {
        Self::refusal(entry, Self::is_name(prefix), Self::covers_reserved(prefix))
    }

    fn refusal(entry: &str, is_name: bool, is_reserved: bool) -> Option<String> {
        [
            (entry == Self::EVERYTHING).then(Self::everything_message),
            (!is_name).then(|| Self::malformed_message(entry)),
            is_reserved.then(|| Self::reserved_message(entry)),
        ]
        .into_iter()
        .flatten()
        .next()
    }

    fn covers_reserved(prefix: &str) -> bool {
        let prefix = prefix.to_ascii_uppercase();
        let proxy = Self::RESERVED_NAMES
            .iter()
            .any(|reserved| reserved.starts_with(&prefix));
        let channel = Self::HANDLER_CHANNEL_PREFIX.starts_with(&prefix)
            || prefix.starts_with(Self::HANDLER_CHANNEL_PREFIX);
        [proxy, channel].contains(&true)
    }

    fn starts_name(byte: u8) -> bool {
        [byte.is_ascii_alphabetic(), byte == b'_'].contains(&true)
    }

    fn continues_name(byte: u8) -> bool {
        [byte.is_ascii_alphanumeric(), byte == b'_'].contains(&true)
    }

    fn everything_message() -> String {
        String::from(
            "yon.server.environment cannot contain \"*\": it would pass every variable of the environment of yckr --k to handlers. List names or prefixes, such as \"HOME\" or \"HD_*\".",
        )
    }

    fn malformed_message(entry: &str) -> String {
        format!(
            "yon.server.environment entry \"{entry}\" is not a variable name or a prefix pattern. Use ASCII letters, digits and underscores, beginning with a letter or underscore, and an optional \"*\" at the end, such as \"HOME\" or \"HD_*\"."
        )
    }

    fn reserved_message(entry: &str) -> String {
        format!(
            "yon.server.environment entry \"{entry}\" would pass the own variables of yckr --k to handlers: the proxy settings of the outgoing request guard (HTTP_PROXY, HTTPS_PROXY, ALL_PROXY, NO_PROXY and NODE_USE_ENV_PROXY) or the YON_ values it gives each handler. List only the application's own variables."
        )
    }
}
