use yckr_core::safety::ServerHost;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ServerOverrides {
    pub profiles: Vec<String>,
    pub host: Option<ServerHost>,
    pub port: Option<u16>,
}

impl ServerOverrides {
    #[must_use]
    pub fn with_profiles(profiles: &[&str]) -> Self {
        let profiles = profiles
            .iter()
            .map(|profile| (*profile).to_owned())
            .collect();
        Self {
            profiles,
            ..Self::default()
        }
    }
}
