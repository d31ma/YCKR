use crate::failure::Failure;
use crate::native_config::{manifest_head, read_manifest};
use crate::valid_route::valid_route;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Default)]
pub struct SiteSettings {
    pub scripts: Vec<String>,
    pub blocking_scripts: Vec<String>,
    pub styles: Vec<String>,
    pub style_sources: BTreeMap<String, crate::style_source::StyleSource>,
    pub script_sources: BTreeMap<String, crate::vendor_provenance::VendorProvenance>,
    pub cache_rules: Vec<CacheRule>,
    pub metadata: SiteMetadata,
    pub manifest_head: String,
    pub origin: Option<String>,
    pub sitemap: BTreeMap<String, SitemapValues>,
    pub browser_apis: Vec<String>,
    pub elements: Vec<String>,
    pub yon_origin: Option<String>,
    pub yon_origins: BTreeMap<String, String>,
    pub link_hosts: Vec<String>,
    pub outgoing_hosts: Vec<String>,
    pub peers: crate::peers_member::PeersMember,
    pub camera_reason: Option<String>,
    pub blob_limits: crate::blob_limits::BlobLimits,
    pub apps: BTreeMap<String, String>,
    pub layout: Option<String>,
    pub image_hosts: crate::image_hosts::ImageHosts,
    pub viewport_fit: crate::viewport_fit::ViewportFit,
    pub native_views: Option<bool>,
}

impl SiteSettings {
    const MAX_ORIGIN_LENGTH: usize = 256;
    const CAMERA_GRANT: &'static str = "camera";
    const TRANSFER_GRANTS: [&'static str; 2] = ["files", "blobs"];

    pub fn load(project_root: &Path) -> Result<Self, Failure> {
        let manifest = read_manifest(project_root)?;
        manifest.map_or(Ok(Self::default()), Self::from_manifest)
    }

    pub fn from_captured_manifest(bytes: Option<&[u8]>) -> Result<Self, Failure> {
        let manifest = crate::native_config::WebAppManifest::from_captured(bytes)?;
        manifest.map_or(Ok(Self::default()), Self::from_manifest)
    }

    fn from_manifest(manifest: crate::native_config::WebAppManifest) -> Result<Self, Failure> {
        let manifest_head = manifest_head(&manifest);
        let link_hosts = manifest.link_hosts();
        let camera_reason = Self::camera_reason(&manifest);
        let tac = manifest.into_tac();
        Self::validate_origin(tac.origin.as_deref())?;
        validate_document_paths("scripts", &tac.scripts)?;
        validate_document_paths("blockingScripts", &tac.blocking_scripts)?;
        validate_document_paths("styles", &tac.styles)?;
        Self::validate_source_paths(tac.style_sources.keys())?;
        Self::validate_source_paths(tac.script_sources.keys())?;
        let cache_rules = compile_cache_rules(tac.cache)?;
        let browser_apis = crate::browser_api_grants::BrowserApiGrants::checked(tac.browser_apis)?;
        let outgoing_hosts = Self::upload_hosts(&browser_apis, tac.outgoing.as_ref())?;
        let peers = crate::peers_member::PeersMember::checked(
            tac.peers,
            &browser_apis,
            tac.outgoing.as_ref(),
        )?;
        let blob_limits = tac.storage.unwrap_or_default().blob_limits()?;
        let yon = tac.yon.unwrap_or_default();
        validate_sitemap(tac.origin.as_deref(), &tac.sitemap)?;
        tac.metadata.validate()?;
        let image_hosts = crate::image_hosts::ImageHosts::checked(tac.image_hosts)?;
        let metadata = Self::resolved_metadata(tac.metadata, tac.origin.as_deref());
        Ok(Self {
            scripts: tac.scripts,
            blocking_scripts: tac.blocking_scripts,
            styles: tac.styles,
            style_sources: tac.style_sources,
            script_sources: tac.script_sources,
            cache_rules,
            metadata,
            manifest_head,
            origin: tac.origin,
            sitemap: tac.sitemap,
            browser_apis,
            elements: tac.elements,
            yon_origin: yon.origin(),
            yon_origins: yon.origins(),
            link_hosts,
            outgoing_hosts,
            peers,
            camera_reason,
            blob_limits,
            apps: tac.apps,
            layout: tac.layout,
            image_hosts,
            viewport_fit: tac.viewport_fit,
            native_views: tac.native_views.map(|member| member.enabled),
        })
    }

    fn camera_reason(manifest: &crate::native_config::WebAppManifest) -> Option<String> {
        manifest
            .browser_api_permissions()
            .usage(Self::CAMERA_GRANT)
            .map(String::from)
    }

    fn upload_hosts(
        browser_apis: &[String],
        outgoing: Option<&serde_json::Value>,
    ) -> Result<Vec<String>, Failure> {
        if !browser_apis
            .iter()
            .any(|grant| Self::TRANSFER_GRANTS.contains(&grant.as_str()))
        {
            return Ok(Vec::new());
        }
        let declared = crate::native_outgoing_hosts::NativeOutgoingHosts::declared(outgoing)?;
        Ok(declared.hosts().to_vec())
    }

    fn resolved_metadata(mut metadata: SiteMetadata, origin: Option<&str>) -> SiteMetadata {
        let _ = origin.inspect(|origin| metadata.resolve_against(origin));
        metadata
    }

    pub fn mount(project_root: &Path) -> Result<crate::routing::MountPath, Failure> {
        let declared = read_manifest(project_root)
            .ok()
            .flatten()
            .and_then(|manifest| manifest.into_tac().mount);
        Self::parsed_mount(declared)
    }

    fn parsed_mount(declared: Option<String>) -> Result<crate::routing::MountPath, Failure> {
        declared.map_or_else(
            || Ok(crate::routing::MountPath::default()),
            |value| {
                crate::routing::MountPath::parse(&value).map_err(|message| config_failure(&message))
            },
        )
    }

    pub fn include(project_root: &Path) -> Vec<String> {
        read_manifest(project_root)
            .ok()
            .flatten()
            .map(|manifest| manifest.into_tac().include)
            .unwrap_or_default()
    }

    pub fn exports_elements(project_root: &Path) -> bool {
        read_manifest(project_root)
            .ok()
            .flatten()
            .is_some_and(|manifest| !manifest.into_tac().elements.is_empty())
    }

    fn validate_source_paths<'a>(
        mut paths: impl Iterator<Item = &'a String>,
    ) -> Result<(), Failure> {
        paths.try_for_each(|path| {
            crate::style_path::StylePath::validate(path).map_err(config_failure)
        })
    }

    fn validate_origin(origin: Option<&str>) -> Result<(), Failure> {
        let Some(origin) = origin else {
            return Ok(());
        };
        if Self::valid_origin(origin) {
            return Ok(());
        }
        Err(config_failure(
            "Manifest tac.origin must be the site's public address without a path, such as https://example.com.",
        ))
    }

    fn valid_origin(origin: &str) -> bool {
        if origin.len() > Self::MAX_ORIGIN_LENGTH {
            return false;
        }
        let host = match origin.strip_prefix("https://") {
            Some(host) => host,
            None => match origin.strip_prefix("http://") {
                Some(host) => host,
                None => return false,
            },
        };
        if host.is_empty() || host.chars().any(char::is_control) {
            return false;
        }
        !host.contains(['/', '?', '#', '@', '\\', '"', '<', '>', ' '])
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PageMetadata {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub canonical: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub site_name: Option<String>,
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub noindex: Option<bool>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub languages: BTreeMap<String, String>,
}

impl PageMetadata {
    fn merged_with(&self, defaults: &Self) -> Self {
        Self {
            title: self.title.clone().or_else(|| defaults.title.clone()),
            description: self
                .description
                .clone()
                .or_else(|| defaults.description.clone()),
            canonical: self
                .canonical
                .clone()
                .or_else(|| defaults.canonical.clone()),
            image: self.image.clone().or_else(|| defaults.image.clone()),
            site_name: self
                .site_name
                .clone()
                .or_else(|| defaults.site_name.clone()),
            lang: self.lang.clone().or_else(|| defaults.lang.clone()),
            noindex: self.noindex.or(defaults.noindex),
            keywords: self.keywords_or(defaults),
            author: self.author.clone().or_else(|| defaults.author.clone()),
            languages: self.languages.clone(),
        }
    }

    fn keywords_or(&self, defaults: &Self) -> Vec<String> {
        if self.keywords.is_empty() {
            return defaults.keywords.clone();
        }
        self.keywords.clone()
    }

    fn resolve_against(&mut self, origin: &str) {
        let links = [&mut self.canonical, &mut self.image]
            .into_iter()
            .flatten()
            .chain(self.languages.values_mut());
        for value in links {
            if value.starts_with('/') && !value.starts_with("//") {
                *value = format!("{origin}{value}");
            }
        }
    }

    pub fn is_hidden_from_search(&self) -> bool {
        self.noindex == Some(true)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteMetadata {
    #[serde(default)]
    defaults: PageMetadata,
    #[serde(default)]
    routes: BTreeMap<String, PageMetadata>,
}

impl SiteMetadata {
    pub fn for_route(&self, route: &str) -> Option<PageMetadata> {
        let merged = match self.routes.get(route) {
            Some(entry) => entry.merged_with(&self.defaults),
            None => self.defaults.clone(),
        };
        if merged == PageMetadata::default() {
            return None;
        }
        Some(merged)
    }

    fn validate(&self) -> Result<(), Failure> {
        crate::page_languages::PageLanguages::validate_defaults(&self.defaults)?;
        self.routes.iter().try_for_each(|(route, metadata)| {
            crate::page_languages::PageLanguages::validate_route(route, metadata)
        })
    }

    fn resolve_against(&mut self, origin: &str) {
        self.defaults.resolve_against(origin);
        for entry in self.routes.values_mut() {
            entry.resolve_against(origin);
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitemapValues {
    pub data: String,
    pub values: String,
    #[serde(default)]
    pub field: Option<String>,
}

fn validate_sitemap(
    origin: Option<&str>,
    sitemap: &BTreeMap<String, SitemapValues>,
) -> Result<(), Failure> {
    if !sitemap.is_empty() && origin.is_none() {
        return Err(config_failure(
            "Manifest tac.sitemap needs tac.origin, the site's public address.",
        ));
    }
    for (route, values) in sitemap {
        validate_sitemap_route(route)?;
        validate_sitemap_values(route, values)?;
    }
    Ok(())
}

fn validate_sitemap_route(route: &str) -> Result<(), Failure> {
    let mut variables = 0;
    for segment in route.split('/') {
        if segment.starts_with('_') {
            variables += 1;
        }
    }
    if valid_route(route) && variables == 1 {
        return Ok(());
    }
    Err(config_failure(&format!(
        "Manifest tac.sitemap route '{route}' must be a page route with one path variable, such as /docs/_topic."
    )))
}

fn validate_sitemap_values(route: &str, values: &SitemapValues) -> Result<(), Failure> {
    let data = &values.data;
    if !data.starts_with("/shared/") || data.contains(['?', '#']) || !local_document_path(data) {
        return Err(config_failure(&format!(
            "Manifest tac.sitemap data '{data}' for '{route}' must be a JSON file under /shared/, such as /shared/data/topics.json."
        )));
    }
    if !values.values.is_empty() && !values.values.starts_with('/') {
        return Err(config_failure(&format!(
            "Manifest tac.sitemap values for '{route}' must be a JSON pointer to a list, such as /topics."
        )));
    }
    if values.field.as_deref().is_some_and(str::is_empty) {
        return Err(config_failure(&format!(
            "Manifest tac.sitemap field for '{route}' must name a member of each listed object."
        )));
    }
    Ok(())
}

struct DocumentPath;

impl DocumentPath {
    const MAX_ENTRIES: usize = 8;
    const MAX_LENGTH: usize = 256;
}

fn validate_document_paths(member: &str, declared: &[String]) -> Result<(), Failure> {
    if declared.len() > DocumentPath::MAX_ENTRIES {
        return Err(config_failure(&format!(
            "Manifest tac.{member} lists more than 8 entries."
        )));
    }
    for source in declared {
        if !local_document_path(source) {
            return Err(config_failure(&format!(
                "'{source}' in tac.{member} must be a local absolute project path of at most 256 characters, without ambiguous separators, traversal, or control characters."
            )));
        }
    }
    Ok(())
}

fn local_document_path(source: &str) -> bool {
    if source.len() > DocumentPath::MAX_LENGTH || source.chars().any(char::is_control) {
        return false;
    }
    let path = source.split(['?', '#']).next().unwrap_or(source);
    if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
        return false;
    }
    let normalized = path.to_ascii_lowercase().replace("%2e", ".");
    !normalized.contains("..") && !normalized.contains("%2f") && !normalized.contains("%5c")
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CacheRule {
    pub pattern: String,
    pub policy: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCacheRule {
    path: String,
    policy: String,
}

impl RawCacheRule {
    const MAX_RULES: usize = 64;
    const MAX_PATH_LENGTH: usize = 256;
    const POLICIES: [&str; 3] = ["cache-first", "network-first", "no-store"];
    const WILDCARD_PATTERN: &str = "[^?]*";

    fn path_character_is_allowed(character: char) -> bool {
        character.is_ascii_alphanumeric() || matches!(character, '/' | '-' | '_' | '.')
    }
}

fn compile_cache_rules(declared: Vec<RawCacheRule>) -> Result<Vec<CacheRule>, Failure> {
    if declared.len() > RawCacheRule::MAX_RULES {
        return Err(config_failure(
            "Manifest tac.cache declares more than 64 cache rules.",
        ));
    }
    let mut rules = Vec::with_capacity(declared.len());
    for raw in declared {
        rules.push(cache_rule(raw)?);
    }
    Ok(rules)
}

fn cache_rule(raw: RawCacheRule) -> Result<CacheRule, Failure> {
    if !RawCacheRule::POLICIES.contains(&raw.policy.as_str()) {
        return Err(config_failure(&format!(
            "'{}' is not a cache policy. Use cache-first, network-first or no-store.",
            raw.policy
        )));
    }
    if !raw.path.starts_with('/') || raw.path.len() > RawCacheRule::MAX_PATH_LENGTH {
        return Err(config_failure(&format!(
            "Cache path '{}' must be an absolute path of at most 256 characters.",
            raw.path
        )));
    }
    let mut pattern = String::from("^");
    for (index, part) in raw.path.split('*').enumerate() {
        if index > 0 {
            pattern.push_str(RawCacheRule::WILDCARD_PATTERN);
        }
        for character in part.chars() {
            if !RawCacheRule::path_character_is_allowed(character) {
                return Err(config_failure(&format!(
                    "Cache path '{}' may contain only letters, digits, '/', '-', '_', '.' and '*'.",
                    raw.path
                )));
            }
            if character == '.' {
                pattern.push('\\');
            }
            pattern.push(character);
        }
    }
    pattern.push('$');
    Ok(CacheRule {
        pattern,
        policy: raw.policy,
    })
}

use crate::config_failure::config_failure;
