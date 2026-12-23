use crate::config_failure::config_failure;
use crate::failure::Failure;
use crate::safety::DeclaredHosts;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ImageHosts {
    hosts: Vec<String>,
}

impl ImageHosts {
    const MAX_HOSTS: usize = 64;
    const MESSAGE: &'static str = "Manifest tac.imageHosts must list at most 64 host names without scheme or port, such as \"images.example.com\", or \"*.example.com\" for its subdomains. Pages may then show https pictures from these hosts.";

    pub fn checked(declared: Vec<String>) -> Result<Self, Failure> {
        let checks = [
            declared.len() <= Self::MAX_HOSTS,
            declared
                .iter()
                .all(|host| DeclaredHosts::is_name_entry(host)),
        ];
        if checks.contains(&false) {
            return Err(config_failure(Self::MESSAGE));
        }
        Ok(Self {
            hosts: declared
                .into_iter()
                .map(|host| host.to_ascii_lowercase())
                .collect(),
        })
    }

    pub fn sources(&self) -> String {
        self.hosts
            .iter()
            .map(|host| format!("https://{host}"))
            .collect::<Vec<_>>()
            .join(" ")
    }
}
