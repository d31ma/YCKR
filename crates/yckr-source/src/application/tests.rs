use super::{ApplicationConfig, ServerOverrides};

use crate::Failure;

use serde_json::{Value, json};

use std::collections::BTreeMap;

use std::path::Path;

use tempfile::TempDir;

fn temporary_directory() -> TempDir {
    tempfile::tempdir().unwrap_or_else(|_| unreachable!())
}

fn create_directory(path: &Path) {
    std::fs::create_dir_all(path).unwrap_or_else(|_| unreachable!());
}

fn write(root: &Path, name: &str, source: &str) {
    let path = root.join(name);
    if let Some(parent) = path.parent() {
        create_directory(parent);
    }
    std::fs::write(path, source).unwrap_or_else(|_| unreachable!());
}

fn load(root: &Path) -> Result<ApplicationConfig, Failure> {
    load_with(root, &[], &[])
}

fn load_with(
    root: &Path,
    profiles: &[&str],
    variables: &[(&str, &str)],
) -> Result<ApplicationConfig, Failure> {
    let mut environment = BTreeMap::new();
    for (name, value) in variables {
        environment.insert(String::from(*name), String::from(*value));
    }
    let overrides = ServerOverrides::with_profiles(profiles);
    ApplicationConfig::load_with_environment(root, &overrides, &environment)
}

fn refusal(source: &str, secrets: &str) -> String {
    configured(source, secrets)
        .err()
        .unwrap_or_else(|| unreachable!())
        .to_string()
}

fn loaded(result: Result<ApplicationConfig, Failure>) -> ApplicationConfig {
    result.unwrap_or_else(|error| panic!("{error}"))
}

fn configured(source: &str, secrets: &str) -> Result<ApplicationConfig, Failure> {
    let root = temporary_directory();
    write(root.path(), "server/application.json", source);
    write(root.path(), ".env", secrets);
    load(root.path())
}

fn json(config: &ApplicationConfig) -> Value {
    serde_json::from_str(config.handler_json().unwrap_or("{}")).unwrap_or_else(|_| unreachable!())
}

fn object_with_keys(count: usize) -> String {
    let mut members = Vec::new();
    for index in 0..count {
        members.push(format!("\"key{index}\":0"));
    }
    format!("{{{}}}", members.join(","))
}

#[test]
fn missing_configuration_preserves_defaults() {
    let root = temporary_directory();
    let config = loaded(load(root.path()));
    assert_eq!(config, ApplicationConfig::default());
    assert_eq!(config.host(), None);
    assert_eq!(config.port(), None);
}

#[test]
fn profiles_merge_in_the_order_given_and_the_later_one_wins() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"host":"localhost","port":8080},"catalog":{"page":{"size":20},"enabled":true,"optional":null,"regions":["ca","us"]}}"#,
    );
    write(
        root.path(),
        "server/application.production.json",
        r#"{"server":{"port":9090},"catalog":{"page":{"size":30}}}"#,
    );
    write(
        root.path(),
        "server/application.eu.json",
        r#"{"catalog":{"regions":["de"]}}"#,
    );
    let config = loaded(load_with(root.path(), &["production", "eu"], &[]));
    assert_eq!(config.port(), Some(9090));
    assert_eq!(config.host(), Some(std::net::Ipv4Addr::LOCALHOST.into()));
    assert_eq!(
        json(&config)["yon"]["catalog"],
        json!({"page":{"size":30},"enabled":true,"optional":null,"regions":["de"]})
    );
}

#[test]
fn a_profile_file_with_a_dash_is_refused_and_names_the_dot_form() {
    let root = temporary_directory();
    write(root.path(), "server/application-production.json", "{}");
    let message = load(root.path())
        .err()
        .map(|failure| failure.to_string())
        .unwrap_or_default();
    assert!(
        message.contains("server/application.<profile>.json"),
        "{message}"
    );
}

#[test]
fn a_secret_placeholder_reads_the_process_environment_first() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"datasource":{"password":"${DATABASE_PASSWORD}"}}"#,
    );
    write(root.path(), ".env", "DATABASE_PASSWORD=from-file");
    let config = loaded(load_with(
        root.path(),
        &[],
        &[("DATABASE_PASSWORD", "from-process")],
    ));
    assert_eq!(
        json(&config)["yon"]["datasource"]["password"],
        "from-process"
    );
}

#[test]
fn a_secret_placeholder_reads_dotenv_when_the_process_has_no_value() {
    let config = loaded(configured(
        r#"{"auth":{"signing":{"key":"${AUTH_SIGNING_KEY}"}},"datasource":{"url":"${DATABASE_URL}"}}"#,
        "AUTH_SIGNING_KEY='opaque'\nDATABASE_URL=postgres://catalog:private-canary@db/catalog",
    ));
    assert_eq!(json(&config)["yon"]["auth"]["signing"]["key"], "opaque");
    assert_eq!(
        json(&config)["yon"]["datasource"]["url"],
        "postgres://catalog:private-canary@db/catalog"
    );
}

#[test]
fn a_missing_secret_names_the_key_and_the_property_but_no_value() {
    let message = refusal(
        r#"{"datasource":{"password":"${DATABASE_PASSWORD}"}}"#,
        "OTHER_SECRET=private-canary",
    );
    assert!(message.contains("DATABASE_PASSWORD"), "{message}");
    assert!(message.contains("datasource.password"), "{message}");
    assert!(!message.contains("private-canary"), "{message}");
}

#[test]
fn a_refused_settings_key_is_named_with_its_path_and_without_its_value() {
    for (document, setting) in [
        (
            r#"{"jokes":{"categoriesAddress":"hidden-value"}}"#,
            "'jokes.categoriesAddress'",
        ),
        (r#"{"Jokes":{"address":"hidden-value"}}"#, "'Jokes'"),
        (
            r#"{"jokes":[{"site":{"a_b":"hidden-value"}}]}"#,
            "'jokes.site.a_b'",
        ),
    ] {
        let root = temporary_directory();
        write(root.path(), "server/application.json", document);
        let message = load(root.path())
            .err()
            .map(|failure| failure.to_string())
            .unwrap_or_default();
        assert!(message.contains(setting), "{message}");
        assert!(!message.contains("hidden-value"), "{message}");
    }
}

#[test]
fn a_placeholder_inside_longer_text_is_refused() {
    for source in [
        r#"{"label":"prefix-${TOKEN}"}"#,
        r#"{"label":"${TOKEN}-suffix"}"#,
        r#"{"label":"${lower}"}"#,
        r#"{"label":"${KYCKR_APPLICATION_JSON}"}"#,
    ] {
        assert!(configured(source, "TOKEN=x").is_err(), "{source}");
    }
}

#[test]
fn a_credential_field_must_be_a_placeholder() {
    assert!(configured(r#"{"datasource":{"password":"plain"}}"#, "").is_err());
    assert!(
        configured(
            r#"{"datasource":{"password":"${DB_PASSWORD}"}}"#,
            "DB_PASSWORD=x"
        )
        .is_ok()
    );
}

#[test]
fn dotenv_never_overrides_a_property() {
    let config = loaded(configured(
        r#"{"catalog":{"page":{"size":20}}}"#,
        "YON_CATALOG_PAGE_SIZE=40\nCATALOG_PAGE_SIZE=40",
    ));
    assert_eq!(json(&config)["yon"]["catalog"], json!({"page":{"size":20}}));
}

#[test]
fn the_public_manifest_refuses_a_placeholder() {
    let root = temporary_directory();
    write(
        root.path(),
        "client/manifest.json",
        r#"{"name":"Catalog","tac":{"api":{"url":"${API_URL}"}}}"#,
    );
    assert!(ApplicationConfig::load_client(root.path()).is_err());
}

#[test]
fn parent_environment_never_provides_configuration_or_secrets() {
    let root = temporary_directory();
    let config = loaded(load_with(
        root.path(),
        &[],
        &[
            ("HOST", "bad"),
            ("PORT", "1"),
            ("YON_HOST", "bad"),
            ("YON_PORT", "2"),
            ("YON_DATASOURCE_PASSWORD", "private-canary"),
            ("KYCKR_APPLICATION_JSON", "untrusted"),
        ],
    ));
    assert_eq!(config, ApplicationConfig::default());
}

#[test]
fn explicit_endpoint_overrides_supersede_invalid_file_endpoints() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"host":"not-an-ip","port":"not-a-port"}}"#,
    );
    let overrides = ServerOverrides {
        host: yckr_core::safety::ServerHost::parse("127.0.0.1"),
        port: Some(0),
        ..ServerOverrides::default()
    };
    let config = loaded(ApplicationConfig::load_from_root(
        root.path(),
        &|_| Ok(None),
        &overrides,
    ));
    assert_eq!(config.port(), Some(0));
    assert_eq!(json(&config)["yon"]["server"]["host"], "127.0.0.1");
}

#[test]
fn a_server_host_under_localhost_binds_loopback_and_keeps_its_name() {
    let config = loaded(configured(r#"{"server":{"host":"Shop.localhost"}}"#, ""));
    assert_eq!(config.host(), Some(std::net::Ipv4Addr::LOCALHOST.into()));
    assert_eq!(json(&config)["yon"]["server"]["host"], "shop.localhost");
    let root = temporary_directory();
    let overrides = ServerOverrides {
        host: yckr_core::safety::ServerHost::parse("admin.localhost"),
        ..ServerOverrides::default()
    };
    let explicit = loaded(ApplicationConfig::load_from_root(
        root.path(),
        &|_| Ok(None),
        &overrides,
    ));
    assert_eq!(json(&explicit)["yon"]["server"]["host"], "admin.localhost");
}

#[test]
fn dotenv_values_are_opaque_and_not_interpolated() {
    let secrets = "# comment\nCUSTOM_VALUE='${NEVER_EXPAND} $(no-command) #literal'\nOTHER_VALUE=\"a=b\"\nEMPTY=\n";
    let config = loaded(configured(
        r#"{"custom":"${CUSTOM_VALUE}","other":"${OTHER_VALUE}","empty":"${EMPTY}"}"#,
        secrets,
    ));
    assert_eq!(
        json(&config)["yon"]["custom"],
        "${NEVER_EXPAND} $(no-command) #literal"
    );
    assert_eq!(json(&config)["yon"]["other"], "a=b");
    assert_eq!(json(&config)["yon"]["empty"], "");
}

#[test]
fn malformed_or_reserved_dotenv_names_are_rejected() {
    for source in [
        "lower=value",
        "3VALUE=value",
        "_TOKEN=value",
        "TO-KEN=value",
        "export TOKEN=value",
        "TOKEN",
        "TOKEN='unclosed",
        "TOKEN=x\nTOKEN=y",
        "KYCKR_APPLICATION_JSON=x",
        "KYCKR_RESOURCE_ENDPOINT=x",
        "KYCKR_RESOURCE_TOKEN=x",
        "YON_SERVER_PORT=8000",
        "YON_SERVER=x",
        "YON_HOST=x",
        "YON_PORT=x",
        "YON_ISOLATION=process",
        "YON_FIRECRACKER_DRIVER=x",
        "KYCKR_HANDLER_PROTOCOL=x",
        "YON_SKIP_BUNDLE=x",
        "YON_JAVASCRIPT_RUNTIME=x",
        "YON_PYTHON_RUNTIME=x",
        "YON_RUBY_RUNTIME=x",
        "TOKEN=x\u{0000}y",
    ] {
        assert!(configured("{}", source).is_err(), "{source}");
    }
}

#[test]
fn authoring_rejects_credential_fields() {
    for key in [
        "password",
        "passwd",
        "secret",
        "secrets",
        "token",
        "tokens",
        "credential",
        "credentials",
        "privatekey",
        "signingkey",
        "apikey",
        "accesskey",
        "clientsecret",
    ] {
        assert!(configured(&json!({key:null}).to_string(), "").is_err());
    }
    assert!(configured(r#"{"key":"lookup-key"}"#, "").is_ok());
}

#[test]
fn authoring_errors_for_credentials_and_placeholders_omit_the_value() {
    for source in [
        r#"{"datasource":{"password":"private-canary"}}"#,
        r#"{"tokens":"private-canary"}"#,
        r#"{"auth":{"signing":{"key":"private-canary"}}}"#,
        r#"{"items":[{"clientsecret":"private-canary"}]}"#,
        r#"{"url":"postgres://user:private-canary@host/db"}"#,
        r#"{"value":"${YON_TOKEN}"}"#,
    ] {
        let error = configured(source, "")
            .err()
            .unwrap_or_else(|| unreachable!());
        assert!(!error.to_string().contains("private-canary"));
    }
}

#[test]
fn v3_schema_examples_match_the_runtime_authoring_boundary() {
    let valid = include_str!("../../../../api/application-config/v3/examples/valid.json");
    let invalid = include_str!("../../../../api/application-config/v3/examples/invalid.json");
    assert!(configured(valid, "").is_ok());
    assert!(configured(invalid, "").is_err());
}

#[test]
fn malformed_or_unsafe_configuration_is_rejected() {
    for source in [
        "[]",
        "null",
        "{} true",
        r#"{"yon":{}}"#,
        r#"{"tac":{}}"#,
        r#"{"server":{},"server":{}}"#,
        r#"{"x":1,"x":2}"#,
        r#"{"__proto__":{}}"#,
        r#"{"constructor":{}}"#,
        r#"{"page_size":1}"#,
        r#"{"Page":1}"#,
        r#"{"page.size":1}"#,
        "null",
        r#"{"server":{"port":65536}}"#,
        r#"{"server":{"port":null}}"#,
        r#"{"server":{"host":false}}"#,
        r#"{"server":{"port":"-1"}}"#,
        r#"{"server":{"host":"example.com"}}"#,
        r#"{"server":{"typo":true}}"#,
        r#"{"value":"line\nfeed"}"#,
    ] {
        assert!(configured(source, "").is_err());
    }
}

#[test]
fn profiles_are_optional_until_selected_and_paths_are_bounded() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.development.json",
        "invalid",
    );
    assert!(load(root.path()).is_ok());
    for profile in [
        "",
        "../secret",
        "dev/prod",
        "dev,prod",
        "dev_prod",
        "missing",
    ] {
        assert!(load_with(root.path(), &[profile], &[]).is_err());
    }
}

#[test]
fn source_and_resolved_output_are_bounded() {
    assert!(configured(&" ".repeat(65_537), "").is_err());
    assert!(configured("{}", &format!("TOKEN={}", "x".repeat(16_385))).is_err());
    let deep = format!("{}0{}", "[".repeat(17), "]".repeat(17));
    assert!(configured(&deep, "").is_err());
    assert!(configured(&object_with_keys(129), "").is_err());
    let dotenv_entries: Vec<String> = (0..129).map(|index| format!("NAME{index}=x")).collect();
    assert!(configured("{}", &dotenv_entries.join("\n")).is_err());
    let source = json!({"label":"x".repeat(8192),"token":"${TOKEN}"}).to_string();
    assert!(configured(&source, &format!("TOKEN={}", "x".repeat(8192))).is_err());
}

#[test]
fn loaded_configuration_is_an_owned_redacted_snapshot() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"label":"first","token":"${TOKEN}"}"#,
    );
    write(root.path(), ".env", "TOKEN=private-canary");
    let config = loaded(load(root.path()));
    write(root.path(), "server/application.json", "{}");
    write(root.path(), ".env", "TOKEN=changed");
    assert_eq!(json(&config)["yon"]["label"], "first");
    assert_eq!(json(&config)["yon"]["token"], "private-canary");
    assert!(!format!("{config:?}").contains("private-canary"));
    assert_eq!(config.clone(), config);
}

#[test]
fn client_projection_never_opens_secrets_or_profiles() {
    let root = temporary_directory();
    write(
        root.path(),
        "client/manifest.json",
        r#"{"name":"Catalog","short_name":"Catalog","icons":[{"src":"/icon.svg"}],"tac":{"api":{"url":"/api"}}}"#,
    );
    write(
        root.path(),
        "server/application.json",
        r#"{"label":"private"}"#,
    );
    create_directory(&root.path().join(".env"));
    write(
        root.path(),
        "server/application.development.json",
        "invalid",
    );
    let config = loaded(ApplicationConfig::load_client(root.path()));
    assert_eq!(json(&config), json!({"tac":{"api":{"url":"/api"}}}));
    write(
        root.path(),
        "server/application.json",
        r#"{"tac":{"api":{"url":"/api"}},"yon":{}}"#,
    );
    assert!(ApplicationConfig::load_client(root.path()).is_err());
    assert!(ApplicationConfig::load(root.path()).is_err());
}

#[test]
fn page_and_frame_settings_never_reach_the_services() {
    let root = temporary_directory();
    write(
        root.path(),
        "client/manifest.json",
        r#"{"name":"Catalog","tac":{"html":{"lang":"en"},"frames":{"files":["/files"]},"api":{"url":"/api"}}}"#,
    );
    let config = loaded(ApplicationConfig::load_client(root.path()));
    assert_eq!(json(&config), json!({"tac":{"api":{"url":"/api"}}}));
}

#[test]
fn a_root_tachyon_json_is_refused_and_names_the_manifest() {
    let root = temporary_directory();
    write(
        root.path(),
        "tachyon.json",
        r#"{"application":{"name":"App","id":"dev.example.app","version":"1","entry_route":"/"}}"#,
    );
    for result in [
        ApplicationConfig::load_client(root.path()),
        load(root.path()),
    ] {
        let Err(failure) = result else {
            panic!("tachyon.json was accepted");
        };
        let text = failure.to_string();
        assert!(
            text.contains("client/manifest.json under tac.application"),
            "{text}"
        );
    }
}

#[test]
fn every_tac_config_file_is_refused_and_names_the_manifest() {
    for name in ["tac.config.js", "tac.config.mjs", "tac.config.ts"] {
        let root = temporary_directory();
        write(
            root.path(),
            name,
            "export default class Configuration { static scripts = [] }",
        );
        for result in [
            ApplicationConfig::load_client(root.path()),
            load(root.path()),
        ] {
            let Err(failure) = result else {
                panic!("{name} was accepted");
            };
            let text = failure.to_string();
            assert!(text.contains("tac.config is no longer read"), "{text}");
            assert!(text.contains("tac.metadata.routes"), "{text}");
            assert!(text.contains("tac.sitemap"), "{text}");
        }
    }
}

#[test]
fn tachyon_settings_in_the_tac_member_are_not_service_configuration() {
    let root = temporary_directory();
    write(
        root.path(),
        "client/manifest.json",
        r#"{"tac":{"api":{"url":"/api"},"origin":"https://shop.example","metadata":{"routes":{"/docs/_topic":{"siteName":"Shop"}}},"application":{"id":"dev.example.shop","window":{"minWidth":320}}}}"#,
    );
    let config = loaded(ApplicationConfig::load_client(root.path()));
    assert_eq!(json(&config), json!({"tac":{"api":{"url":"/api"}}}));
    write(
        root.path(),
        "client/manifest.json",
        r#"{"tac":{"apiUrl":"/api"}}"#,
    );
    assert!(ApplicationConfig::load_client(root.path()).is_err());
}

#[test]
fn build_settings_in_the_tac_member_cannot_be_bound_by_services() {
    let root = temporary_directory();
    write(
        root.path(),
        "client/manifest.json",
        r#"{"tac":{"api":{"url":"/api"},"outgoing":{"hosts":["api.example.com"]},"budgets":{"default":{"javascript":"80 KiB"}},"visibility":{"check":false},"types":{"check":false},"tests":{"check":false},"accessibility":{"check":false},"simplify":{"suggest":false},"go":{"compiler":"tinygo"},"dotnet":{"aot":true},"application":{"window":{"titleBar":"integrated","titleBarButtonInset":{"leading":12,"top":8}}},"nativeCapabilities":["filePicker"],"yon":{"origin":"https://api.example.com"}}}"#,
    );
    let config = loaded(ApplicationConfig::load_client(root.path()));
    assert_eq!(json(&config), json!({"tac":{"api":{"url":"/api"}}}));
}

#[cfg(unix)]
#[test]
fn symlinks_sockets_and_directories_are_rejected_for_both_private_files() {
    for name in ["server/application.json", ".env"] {
        for destination in ["missing", "real"] {
            let root = temporary_directory();
            write(root.path(), "real", "{}");
            create_directory(&root.path().join("server"));
            std::os::unix::fs::symlink(destination, root.path().join(name))
                .unwrap_or_else(|_| unreachable!());
            assert!(load(root.path()).is_err());
        }
        let root = temporary_directory();
        create_directory(&root.path().join("server"));
        let _socket = std::os::unix::net::UnixListener::bind(root.path().join(name))
            .unwrap_or_else(|_| unreachable!());
        assert!(load(root.path()).is_err());
        let root = temporary_directory();
        create_directory(&root.path().join("server"));
        create_directory(&root.path().join(name));
        assert!(load(root.path()).is_err());
    }
}

#[test]
fn the_topic_log_folder_is_read_as_text() {
    let unset = loaded(configured("{}", ""));
    assert_eq!(unset.topics_directory(), None);
    let set = loaded(configured(
        r#"{"topics":{"directory":"storage/events"}}"#,
        "",
    ));
    assert_eq!(set.topics_directory(), Some("storage/events"));
    assert!(configured(r#"{"topics":{"directory":7}}"#, "").is_err());
}

#[test]
fn trusted_proxies_accept_addresses_and_ranges() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"proxies":["127.0.0.1","10.0.0.0/8"]}}"#,
    );

    let config = loaded(load(root.path()));

    assert!(config.trusted_proxies().contains([10, 1, 2, 3].into()));
    assert!(!config.trusted_proxies().contains([192, 0, 2, 1].into()));
}

#[test]
fn app_origins_list_the_origins_that_may_call_yon_from_another_origin() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"origins":["yckr-app://bundle","https://appassets.yckr.local"]}}"#,
    );

    let config = loaded(load(root.path()));

    assert!(config.app_origins().allows("yckr-app://bundle"));
    assert!(config.app_origins().allows("https://appassets.yckr.local"));
    assert!(!config.app_origins().allows("https://yckr.local"));
}

#[test]
fn app_origins_refuse_anything_but_an_origin() {
    for origins in [
        r#""yckr-app://bundle""#,
        r#"["https://app.example.com/"]"#,
        r#"["*"]"#,
    ] {
        let root = temporary_directory();
        write(
            root.path(),
            "server/application.json",
            &format!(r#"{{"server":{{"origins":{origins}}}}}"#),
        );

        let failure = load(root.path()).err().map(|failure| failure.to_string());

        assert!(
            failure.is_some_and(|message| message.contains("yon.server.origins")),
            "{origins}"
        );
    }
}

#[test]
fn trusted_proxies_refuse_host_names() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"proxies":["proxy.example"]}}"#,
    );

    let failure = load(root.path()).err().map(|failure| failure.to_string());

    assert!(
        failure.is_some_and(|message| message.contains("proxies")),
        "a host name is not a proxy address"
    );
}

#[test]
fn handler_environment_accepts_names_and_prefix_patterns() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"environment":["HOME","HD_*"]}}"#,
    );

    let config = loaded(load(root.path()));

    assert!(config.handler_environment().names().contains("HOME"));
    assert!(config.handler_environment().prefixes().contains("HD_"));
}

#[test]
fn handler_environment_is_empty_by_default() {
    let root = temporary_directory();
    write(root.path(), "server/application.json", r#"{"server":{}}"#);

    let config = loaded(load(root.path()));

    assert!(config.handler_environment().names().is_empty());
    assert!(config.handler_environment().prefixes().is_empty());
}

#[test]
fn handler_environment_refuses_everything_and_proxy_variables() {
    for (entries, expected) in [
        (r#"["*"]"#, "every variable"),
        (r#"["HTTP*"]"#, "own variables of yckr --k"),
        (r#"["ALL_PROXY"]"#, "own variables of yckr --k"),
        (r#"["NODE_USE_ENV_PROXY"]"#, "own variables of yckr --k"),
        (r#"["NO_PROXY"]"#, "own variables of yckr --k"),
        (r#"["https_proxy"]"#, "own variables of yckr --k"),
        (r#"["BAD-NAME"]"#, "not a variable name"),
        (r#""HOME""#, "must be a list"),
        (r"[7]", "must be a list"),
    ] {
        let root = temporary_directory();
        write(
            root.path(),
            "server/application.json",
            &format!(r#"{{"server":{{"environment":{entries}}}}}"#),
        );

        let message = load(root.path())
            .err()
            .map(|failure| failure.to_string())
            .unwrap_or_default();

        assert!(message.contains("YC2010"), "{entries}: {message}");
        assert!(message.contains(expected), "{entries}: {message}");
    }
}

#[test]
fn the_request_body_limit_defaults_to_one_mebibyte_and_accepts_up_to_twelve() {
    let root = temporary_directory();
    write(root.path(), "server/application.json", r#"{"server":{}}"#);
    assert_eq!(loaded(load(root.path())).max_request_bytes(), 1_048_576);
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"maxbody":12582912}}"#,
    );
    assert_eq!(loaded(load(root.path())).max_request_bytes(), 12_582_912);
    for refused in ["0", "12582913", "\"big\"", "1.5"] {
        write(
            root.path(),
            "server/application.json",
            &format!(r#"{{"server":{{"maxbody":{refused}}}}}"#),
        );
        let failure = load(root.path()).err().map(|failure| failure.to_string());
        assert!(
            failure.is_some_and(|message| message.contains("maxbody")),
            "{refused} is refused"
        );
    }
}

#[test]
fn outgoing_private_hosts_are_read_from_the_application_configuration() {
    let config = loaded(configured(
        r#"{"outgoing":{"hosts":["keycloak"],"private":[{"host":"keycloak","networks":["172.16.0.0/12"]}]}}"#,
        "",
    ));

    assert!(
        config
            .private_hosts()
            .admits("keycloak", [172, 18, 0, 4].into())
    );
    assert!(
        !config
            .private_hosts()
            .admits("keycloak", [10, 0, 0, 4].into())
    );
}

#[test]
fn an_outgoing_private_host_missing_from_outgoing_hosts_stops_the_server() {
    let failure = configured(
        r#"{"outgoing":{"hosts":["router"],"private":[{"host":"keycloak","networks":["172.16.0.0/12"]}]}}"#,
        "",
    )
    .err()
    .map(|failure| failure.to_string())
    .unwrap_or_default();

    assert!(failure.contains("YC2010"), "{failure}");
    assert!(failure.contains("yon.outgoing.hosts"), "{failure}");
}

#[test]
fn an_outgoing_private_network_outside_the_private_ranges_stops_the_server() {
    let failure = configured(
        r#"{"outgoing":{"hosts":["keycloak"],"private":[{"host":"keycloak","networks":["169.254.0.0/16"]}]}}"#,
        "",
    )
    .err()
    .map(|failure| failure.to_string())
    .unwrap_or_default();

    assert!(failure.contains("YC2010"), "{failure}");
    assert!(failure.contains("10.0.0.0/8"), "{failure}");
}

#[test]
fn an_outgoing_private_entry_in_a_profile_is_checked_too() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"outgoing":{"hosts":["keycloak"]}}"#,
    );
    write(
        root.path(),
        "server/application.docker.json",
        r#"{"outgoing":{"private":[{"host":"keycloak","networks":["0.0.0.0/0"]}]}}"#,
    );

    let failure = load_with(root.path(), &["docker"], &[])
        .err()
        .map(|failure| failure.to_string())
        .unwrap_or_default();

    assert!(failure.contains("YC2010"), "{failure}");
    assert!(failure.contains("yon.outgoing.private"), "{failure}");
}

#[test]
fn scheduled_workers_run_when_the_server_does_not_say() {
    let root = temporary_directory();
    write(root.path(), "server/application.json", r#"{"server":{}}"#);
    assert!(loaded(load(root.path())).runs_scheduled_workers());
}

#[test]
fn scheduled_workers_run_when_the_server_says_true() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"workers":true}}"#,
    );
    assert!(loaded(load(root.path())).runs_scheduled_workers());
}

#[test]
fn scheduled_workers_stop_when_the_server_says_false() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"workers":false}}"#,
    );
    assert!(!loaded(load(root.path())).runs_scheduled_workers());
}

#[test]
fn a_profile_turns_scheduled_workers_off_over_the_base_file() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"workers":true}}"#,
    );
    write(
        root.path(),
        "server/application.lambda.json",
        r#"{"server":{"workers":false}}"#,
    );
    let config = loaded(load_with(root.path(), &["lambda"], &[]));
    assert!(!config.runs_scheduled_workers());
}

#[test]
fn a_workers_value_that_is_not_true_or_false_stops_loading() {
    let root = temporary_directory();
    write(
        root.path(),
        "server/application.json",
        r#"{"server":{"workers":"false"}}"#,
    );
    let failure = load(root.path())
        .err()
        .map(|failure| failure.to_string())
        .unwrap_or_default();
    assert!(failure.contains("YC2010"), "{failure}");
    assert!(
        failure.contains("yon.server.workers must be true or false"),
        "{failure}"
    );
}
