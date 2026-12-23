use crate::safety::{HostLabel, PrivateHosts};
use cap_std::fs::Dir;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeclaredHosts {
    hosts: Vec<String>,
    setting: &'static str,
    yon_origin: Option<String>,
    named_origins: Vec<String>,
    private: PrivateHosts,
}

impl DeclaredHosts {
    const MANIFEST: &'static str = "client/manifest.json";
    const PUBLISHED_MANIFEST: &'static str = "manifest.webmanifest";
    const APPLICATION: &'static str = "server/application.json";
    const SERVER_FOLDER: &'static str = "server";
    const PROFILE_START: &'static str = "application.";
    const PROFILE_END: &'static str = ".json";
    const CLIENT_POINTER: &'static str = "/tac/outgoing/hosts";
    const SERVER_POINTER: &'static str = "/outgoing/hosts";
    const CLIENT_SETTING: &'static str = "tac.outgoing.hosts in client/manifest.json";
    const SERVER_SETTING: &'static str =
        "outgoing.hosts in server/application.json (yon.outgoing.hosts)";
    const ANY_SUBDOMAIN: &'static str = "*.";
    const SCHEMES: [&'static str; 4] = ["https", "wss", "http", "ws"];
    const SERVER_ORIGIN_POINTER: &'static str = "/tac/yon/origin";
    const SERVER_ORIGINS_POINTER: &'static str = "/tac/yon/origins";

    pub fn tac(project: &Dir) -> Self {
        Self::read(
            project,
            Self::MANIFEST,
            Self::CLIENT_POINTER,
            Self::CLIENT_SETTING,
        )
    }

    pub fn published(bundle: &std::path::Path) -> Self {
        let directory = Dir::open_ambient_dir(bundle, cap_std::ambient_authority());
        directory.map_or_else(
            |_| Self::read_nothing(Self::CLIENT_SETTING),
            |directory| {
                Self::read(
                    &directory,
                    Self::PUBLISHED_MANIFEST,
                    Self::CLIENT_POINTER,
                    Self::CLIENT_SETTING,
                )
            },
        )
    }

    pub fn yon(project: &Dir) -> Self {
        Self::read(
            project,
            Self::APPLICATION,
            Self::SERVER_POINTER,
            Self::SERVER_SETTING,
        )
    }

    pub fn server_in_every_profile(project: &Dir) -> Self {
        let own = Self::yon(project);
        let profiles = Self::profile_files(project)
            .iter()
            .flat_map(|file| {
                Self::read(project, file, Self::SERVER_POINTER, Self::SERVER_SETTING).hosts
            })
            .collect::<Vec<_>>();
        Self {
            hosts: own.hosts.into_iter().chain(profiles).collect(),
            ..own
        }
    }

    fn profile_files(project: &Dir) -> Vec<String> {
        let entries = project.read_dir(Self::SERVER_FOLDER);
        entries
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| Self::is_profile_file(name))
            .map(|name| format!("{}/{name}", Self::SERVER_FOLDER))
            .collect()
    }

    fn is_profile_file(name: &str) -> bool {
        name.strip_prefix(Self::PROFILE_START)
            .and_then(|rest| rest.strip_suffix(Self::PROFILE_END))
            .is_some_and(|profile| !profile.is_empty())
    }

    pub fn named(hosts: &[String], setting: &'static str) -> Self {
        Self {
            hosts: hosts.iter().map(|host| host.to_ascii_lowercase()).collect(),
            setting,
            yon_origin: None,
            named_origins: Vec::new(),
            private: PrivateHosts::default(),
        }
    }

    pub fn with_yon_origin(self, yon_origin: Option<String>) -> Self {
        Self { yon_origin, ..self }
    }

    pub fn with_named_origins(self, named_origins: Vec<String>) -> Self {
        Self {
            named_origins,
            ..self
        }
    }

    pub fn with_private(self, private: PrivateHosts) -> Self {
        Self { private, ..self }
    }

    pub const fn private(&self) -> &PrivateHosts {
        &self.private
    }

    pub fn is_name_entry(entry: &str) -> bool {
        let name = entry.strip_prefix(Self::ANY_SUBDOMAIN).unwrap_or(entry);
        HostLabel::is_name(name)
    }

    pub const fn is_empty(&self) -> bool {
        self.hosts.is_empty()
    }

    pub fn listed(hosts: &[&str], setting: &'static str) -> Self {
        Self {
            hosts: hosts.iter().map(|host| host.to_ascii_lowercase()).collect(),
            setting,
            yon_origin: None,
            named_origins: Vec::new(),
            private: PrivateHosts::default(),
        }
    }

    pub fn allows(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        self.hosts
            .iter()
            .any(|declared| Self::matches(declared, &host))
    }

    pub const fn setting(&self) -> &'static str {
        self.setting
    }

    pub fn connect_sources(&self) -> String {
        let sources: Vec<String> = self
            .hosts
            .iter()
            .flat_map(|host| Self::sources_for(host))
            .chain(
                self.yon_origin
                    .iter()
                    .chain(&self.named_origins)
                    .flat_map(|origin| Self::yon_sources(origin)),
            )
            .collect();
        sources.join(" ")
    }

    fn read(project: &Dir, file: &str, pointer: &str, setting: &'static str) -> Self {
        let document = Self::stored_document(project, file).unwrap_or_default();
        Self {
            hosts: Self::stored_hosts(&document, pointer).unwrap_or_default(),
            setting,
            yon_origin: Self::stored_yon_origin(&document),
            named_origins: Self::stored_named_origins(&document),
            private: PrivateHosts::default(),
        }
    }

    fn read_nothing(setting: &'static str) -> Self {
        Self {
            hosts: Vec::new(),
            setting,
            yon_origin: None,
            named_origins: Vec::new(),
            private: PrivateHosts::default(),
        }
    }

    fn stored_document(project: &Dir, file: &str) -> Option<Value> {
        let bytes = project.read(file).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn stored_hosts(document: &Value, pointer: &str) -> Option<Vec<String>> {
        let listed = document.pointer(pointer)?.as_array()?;
        Some(listed.iter().filter_map(Self::host_name).collect())
    }

    fn stored_yon_origin(document: &Value) -> Option<String> {
        let text = document.pointer(Self::SERVER_ORIGIN_POINTER)?.as_str()?;
        Self::origin_of(text)
    }

    fn stored_named_origins(document: &Value) -> Vec<String> {
        document
            .pointer(Self::SERVER_ORIGINS_POINTER)
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|origins| origins.values())
            .filter_map(Value::as_str)
            .filter_map(Self::origin_of)
            .collect()
    }

    fn origin_of(text: &str) -> Option<String> {
        let origin = url::Url::parse(text).ok()?.origin();
        origin.is_tuple().then(|| origin.ascii_serialization())
    }

    fn yon_sources(origin: &str) -> Vec<String> {
        let socket = origin
            .strip_prefix(Self::SCHEMES[0])
            .map(|rest| format!("{}{rest}", Self::SCHEMES[1]))
            .or_else(|| {
                let rest = origin.strip_prefix(Self::SCHEMES[2])?;
                Some(format!("{}{rest}", Self::SCHEMES[3]))
            });
        std::iter::once(origin.to_owned()).chain(socket).collect()
    }

    fn host_name(value: &Value) -> Option<String> {
        value.as_str().map(str::to_ascii_lowercase)
    }

    fn matches(declared: &str, host: &str) -> bool {
        let parent = declared.strip_prefix(Self::ANY_SUBDOMAIN);
        parent.map_or(declared == host, |parent| Self::below(host, parent))
    }

    fn below(host: &str, parent: &str) -> bool {
        host.strip_suffix(parent)
            .is_some_and(|name| name.ends_with('.'))
    }

    fn sources_for(host: &str) -> Vec<String> {
        Self::SCHEMES
            .iter()
            .map(|scheme| format!("{scheme}://{host}"))
            .collect()
    }
}
