use crate::config_failure::config_failure;
use crate::failure::Failure;
use crate::native_site::PageMetadata;

pub(crate) struct PageLanguages;

impl PageLanguages {
    const MAX_LANGUAGES: usize = 64;
    const MAX_TAG_BYTES: usize = 35;
    const MAX_ADDRESS_BYTES: usize = 2_048;
    const ADDRESS_STARTS: [&'static str; 2] = ["https://", "http://"];

    pub(crate) fn validate_defaults(defaults: &PageMetadata) -> Result<(), Failure> {
        if defaults.languages.is_empty() {
            return Ok(());
        }
        Err(config_failure(
            "Manifest tac.metadata.defaults cannot list languages. Each route has its own addresses, so list them in tac.metadata.routes.",
        ))
    }

    pub(crate) fn validate_route(route: &str, metadata: &PageMetadata) -> Result<(), Failure> {
        let valid = metadata.languages.len() <= Self::MAX_LANGUAGES
            && metadata
                .languages
                .iter()
                .all(|(tag, address)| Self::valid_link(tag, address));
        if valid {
            return Ok(());
        }
        Err(config_failure(&format!(
            "Manifest tac.metadata languages for '{route}' must map at most 64 language tags to addresses, such as \"fr\": \"/fr/about\". A tag has letters, digits and single hyphens, such as pt-BR or x-default. An address starts with '/', https:// or http://."
        )))
    }

    fn valid_link(tag: &str, address: &str) -> bool {
        Self::valid_tag(tag) && Self::valid_address(address)
    }

    fn valid_tag(tag: &str) -> bool {
        tag.len() <= Self::MAX_TAG_BYTES && tag.split('-').all(Self::valid_subtag)
    }

    fn valid_subtag(subtag: &str) -> bool {
        !subtag.is_empty() && subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
    }

    fn valid_address(address: &str) -> bool {
        let local = address.starts_with('/') && !address.starts_with("//");
        let absolute = Self::ADDRESS_STARTS
            .iter()
            .any(|start| address.starts_with(start));
        address.len() <= Self::MAX_ADDRESS_BYTES
            && !address
                .chars()
                .any(|character| character.is_control() || character.is_whitespace())
            && (local || absolute)
    }
}
