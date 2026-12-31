#[cfg(test)]
mod application_type_tests;
pub mod ascii_name;
pub mod class_name_from_file;
pub mod external_command;
pub mod failure;
pub mod groovy_source;
pub mod helper_new_call;
pub mod iso_text;
pub mod joined_text;
pub mod kotlin_home;
pub mod node_driver;
pub mod portable_path;
pub mod python_dates;
pub mod python_parameters;
mod running_group;
pub mod running_groups;
pub mod sorted_json;
pub mod ttid;
pub mod unicode_name;
pub mod wasm_optimizer;
pub mod web_api_clients;

#[macro_export]
macro_rules! one_test_per_case {
    ($module:ident, $check:ident, all $all:expr, [$($name:ident => $case:expr),+ $(,)?]) => {
        mod $module {
            #[allow(unused_imports)]
            use super::*;
            $(
                #[test]
                fn $name() { $check($case); }
            )+
            #[test]
            fn every_case_has_its_own_test() {
                let mut tested = vec![$($case),+];
                let mut all: Vec<_> = $all.into_iter().collect();
                tested.sort(); all.sort();
                assert_eq!(tested, all, "every case needs its own test");
            }
        }
    };
    ($module:ident, async $check:ident, all $all:expr, [$($name:ident => $case:expr),+ $(,)?]) => {
        mod $module {
            #[allow(unused_imports)]
            use super::*;
            $(
                #[tokio::test]
                async fn $name() { $check($case).await; }
            )+
            #[test]
            fn every_case_has_its_own_test() {
                let mut tested = vec![$($case),+];
                let mut all: Vec<_> = $all.into_iter().collect();
                tested.sort(); all.sort();
                assert_eq!(tested, all, "every case needs its own test");
            }
        }
    };
}
pub mod annotation_rule;
pub mod annotation_target;
pub mod base64;
pub mod behavior_input;
pub mod behavior_literal;
pub mod behavior_marker;
pub mod behavior_module;
pub mod behavior_scope;
pub mod behavior_unit;
pub mod blob_limits;
pub mod browser_api_grants;
pub mod browser_api_permissions;
pub mod build_profile;
pub mod cache;
pub mod call_style;
pub mod check_place;
pub mod class_file_name;
pub mod class_table;
pub mod companion_converters;
pub mod companion_failures;
pub mod companion_kind;
pub mod companion_language;
pub mod companion_member;
pub mod companion_names;
pub mod companion_syntax;
pub mod config_failure;
pub mod content_digest;
pub mod content_security_policy;
pub mod cpp_attribute;
pub mod cpp_attributes;
pub mod cpp_class;
pub mod cpp_declaration;
pub mod cpp_failure;
pub mod cpp_file;
pub mod cpp_file_reader;
pub mod cpp_lexer;
pub mod cpp_member;
pub mod cpp_member_end;
pub mod cpp_member_kind;
pub mod cpp_member_reader;
pub mod cpp_parameter;
pub mod cpp_raw_text;
pub mod cpp_shape;
pub mod cpp_source;
pub mod cpp_step;
pub mod cpp_token;
pub mod cpp_tokens;
pub mod cpp_type_text;
pub mod cpp_yon_models;
pub mod csharp;
pub mod csharp_browser_members;
pub mod csharp_model_type;
pub mod csharp_task_answer;
pub mod csharp_task_members;
pub mod csharp_task_models;
pub mod csharp_task_result;
pub mod csharp_task_shape;
pub mod declaration;
pub mod declaration_names;
pub mod declarations;
pub mod declared_service;
pub mod declares_table;
pub mod detached_csharp;
pub mod detached_csharp_consts;
pub mod dotnet_model_languages;
pub mod event_listener;
pub mod event_method;
pub mod event_module;
pub mod event_resource;
pub mod event_stream;
pub mod event_timer;
pub mod event_type;
pub mod framework_marker;
pub mod fsharp_attribute_line;
pub mod fsharp_block_kind;
pub mod fsharp_body;
pub mod fsharp_field_need;
pub mod fsharp_field_needs;
pub mod fsharp_lexer;
pub mod fsharp_line_kind;
pub mod fsharp_lines;
pub mod fsharp_markers;
pub mod fsharp_member_header;
pub mod fsharp_member_line;
pub mod fsharp_member_words;
pub mod fsharp_open_block;
pub mod fsharp_parameters;
pub mod fsharp_record_fields;
pub mod fsharp_shadow;
pub mod fsharp_shadow_writer;
pub mod fsharp_source_line;
pub mod fsharp_syntax;
pub mod fsharp_type;
pub mod fsharp_type_form;
pub mod fsharp_type_header;
pub mod fsharp_type_name;
pub mod fsharp_value;
pub mod fsharp_view;
pub mod gateway;
pub mod gateway_limits;
pub mod go_marker_name;
pub mod go_source;
pub mod html_escape;
pub mod http_client_source;
pub mod identifier;
pub mod instance_name;
pub mod java_builtins;
pub mod java_model_schema;
pub mod java_runtime_section;
pub mod job_rule;
pub mod kotlin_builtins;
pub mod kotlin_member;
pub mod kotlin_member_syntax;
pub mod language_kinds;
pub mod lexical;
pub mod lexical_mask;
#[cfg(test)]
mod login_item_type_tests;
pub mod lower_first;
pub mod lua_body_sanitizer;
pub mod lua_lexer;
pub mod lua_line;
pub mod lua_models;
pub mod lua_shadow;
pub mod lua_shadow_writer;
pub mod lua_syntax;
pub mod lua_types;
pub mod lua_view;
pub mod lua_writer_mode;
pub mod machine_config;
pub mod mapper;
pub mod media_member;
pub mod migration;
pub mod minimum_system;
pub mod model;
pub mod model_blocks;
pub mod model_mapping;
pub mod model_schema;
pub mod modifiers;
pub mod module_failure;
pub mod module_id;
pub mod native_application_lifetime;
pub mod native_capability_grants;
#[cfg(test)]
mod native_capability_grants_tests;
pub mod native_companion;
pub mod native_config;
pub mod native_display;
pub mod native_links;
pub mod native_menu_action;
pub mod native_menu_config;
pub mod native_menu_entry;
pub mod native_menu_shortcut;
pub mod native_orientation;
pub mod native_outgoing_hosts;
pub mod native_route_index;
pub mod native_rust_project;
pub mod native_site;
#[cfg(test)]
mod native_site_settings_tests;
pub mod native_storage;
pub mod native_theme_color;
pub mod native_title_bar;
pub mod native_title_bar_button_inset;
pub mod native_tool_failure;
pub mod native_tray;
pub mod native_tray_material;
mod native_tray_rules;
#[cfg(test)]
mod native_tray_rules_tests;
#[cfg(test)]
mod native_tray_title_width_tests;
pub mod native_tray_window;
pub mod native_tray_window_choice;
mod native_tray_window_choice_visitor;
#[cfg(test)]
mod native_tray_window_tests;
pub mod native_trays;
#[cfg(test)]
mod native_trays_tests;
mod native_trays_visitor;
pub mod native_views_member;
pub mod number_limit;
pub mod optional_type;
pub mod outgoing_hosts_rule;
pub mod page_file_name;
mod page_languages;
pub mod parameter_markers;
pub mod parameter_text;
pub mod peers_member;
pub mod php_doc;
pub mod piece;
pub mod plan;
pub mod planned_method;
pub mod planned_type;
pub mod polyglot;
pub mod polyglot_unit;
pub mod prepared;
pub mod probe_memory;
pub mod program_probe;
pub mod provider_qualifiers;
pub mod quoted_string_escape;
pub mod realm;
pub mod reconnect_policy;
pub mod remote_origin;
pub mod renamed;
pub mod role;
pub mod role_folders;
pub mod route_access;
pub mod route_types;
pub mod routing;
pub mod ruby_lexer;
pub mod rust_arguments;
pub mod rust_collaborators;
pub mod rust_companion_crate;
pub mod rust_construction;
pub mod rust_dependency;
pub mod rust_held_fields;
pub mod rust_model_type;
pub mod rust_native_libraries;
pub mod rust_owner_table;
pub mod rust_task_member;
pub mod rust_wasm_cache;
pub mod safe_path;
pub mod safety;
pub mod schema_marker_names;
pub mod service_roles;
pub mod shadow_lines;
pub mod shape;
pub mod source_mask;
pub mod source_places;
pub mod source_position;
pub mod source_word;
pub mod source_words;
pub mod speculation_rules;
pub mod storage_member;
pub mod stored_state;
pub mod stream_event_name;
pub mod stream_query;
pub mod string_list;
pub mod style_path;
pub mod style_source;
pub mod swift_platform;
pub mod system_version;
pub mod target_floor;
pub mod test_profile;
pub mod tool_skip;
pub mod topic_access;
pub mod topic_table;
pub mod topics;
pub mod type_owner;
pub mod type_place;
pub mod type_place_finder;
pub mod type_refusal;
pub mod type_text;
pub mod valid_icon_source;
pub mod valid_route;
pub mod value_source;
pub mod vendor_provenance;
pub mod view_transition_guard;
pub mod viewport_fit;
pub mod visible_code;
pub mod web_event_models;
pub mod web_event_sender;
pub mod web_event_sources;
pub mod whole_number_range;
pub mod without_bom;
pub mod worker_marker;
pub mod xml_escape;
pub mod yard;
pub mod yon_marker;
pub mod yon_member;
