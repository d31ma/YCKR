pub struct CppPrelude;

impl CppPrelude {
    const INCLUDES: &'static str = include_str!("yckr/includes.hpp");
    const JSON: &'static str = include_str!("yckr/json.hpp");
    const TASK: &'static str = include_str!("yckr/task.hpp");
    const CHECKS: &'static str = include_str!("yckr/checks.hpp");
    const CONVERT: &'static str = include_str!("yckr/convert.hpp");
    const BEHAVIORS: &'static str = include_str!("yckr/behaviors.hpp");
    const STORE: &'static str = include_str!("yckr/store.hpp");
    const SETTINGS: &'static str = include_str!("yckr/settings.hpp");
    pub const MEMORY_ENTITIES: &'static str = include_str!("yckr/memory_entities.hpp");
    const PAGE: &'static str = include_str!("yckr/page.hpp");
    const TICKETS: &'static str = include_str!("yckr/tickets.hpp");
    const PAGE_TASKS: &'static str = include_str!("yckr/page_tasks.hpp");
    const TEST_HOST: &'static str = include_str!("yckr/test_host.hpp");
    const TEST_EVENTS: &'static str = include_str!("yckr/test_events.hpp");
    const HTTP_AND_SETUP: &'static str = concat!(
        include_str!("yckr/http.hpp"),
        include_str!("yckr/setup.hpp"),
        include_str!("yckr/adapters.hpp")
    );
    const TRANSPORT: &'static str = include_str!("yckr/transport.hpp");
    const TEST_TRANSPORT: &'static str = include_str!("yckr/test_transport.hpp");
    const CLIENTS: &'static str = concat!(
        include_str!("yckr/http_client.hpp"),
        include_str!("yckr/web_apis.hpp")
    );
    const NEEDS: &'static str = include_str!("yckr/needs.hpp");
    const TEST_NEEDS: &'static str = include_str!("yckr/test_needs.hpp");
    const SERVICES: &'static str = include_str!("yckr/services.hpp");
    const TEST: &'static str = include_str!("yckr/test.hpp");
    pub const EXPORTS: &'static str = include_str!("yckr/exports.hpp");

    pub fn yon() -> String {
        [
            Self::INCLUDES,
            Self::JSON,
            Self::TASK,
            Self::CHECKS,
            Self::CONVERT,
        ]
        .concat()
    }

    pub fn context() -> String {
        [
            Self::BEHAVIORS,
            Self::STORE,
            Self::SETTINGS,
            Self::HTTP_AND_SETUP,
        ]
        .concat()
    }

    pub fn services() -> &'static str {
        Self::SERVICES
    }

    pub fn test_harness() -> String {
        [Self::TEST_TRANSPORT, Self::TEST_NEEDS, Self::TEST].concat()
    }

    pub fn web() -> String {
        [
            Self::INCLUDES,
            Self::JSON,
            Self::TASK,
            Self::CHECKS,
            Self::CONVERT,
            Self::PAGE,
            Self::BEHAVIORS,
            Self::STORE,
            Self::SETTINGS,
            Self::TICKETS,
            Self::PAGE_TASKS,
            Self::HTTP_AND_SETUP,
            Self::TRANSPORT,
            Self::CLIENTS,
            Self::NEEDS,
            Self::SERVICES,
        ]
        .concat()
    }

    pub fn test() -> String {
        [
            Self::INCLUDES,
            Self::JSON,
            Self::TASK,
            Self::CHECKS,
            Self::CONVERT,
            Self::MEMORY_ENTITIES,
            Self::TEST_HOST,
            Self::BEHAVIORS,
            Self::STORE,
            Self::SETTINGS,
            Self::TICKETS,
            Self::TEST_EVENTS,
            Self::HTTP_AND_SETUP,
            Self::TEST_TRANSPORT,
            Self::CLIENTS,
            Self::TEST_NEEDS,
            Self::SERVICES,
            Self::TEST,
        ]
        .concat()
    }
}

#[cfg(test)]
mod tests {
    use super::CppPrelude;

    fn answered_codes() -> Vec<&'static str> {
        CppPrelude::PAGE
            .lines()
            .filter_map(|line| line.trim().strip_prefix("return coded("))
            .filter_map(|answer| answer.split('"').nth(3))
            .collect()
    }

    #[test]
    fn a_page_answers_native_faults_with_codes_without_a_tool_name() {
        assert_eq!(
            answered_codes(),
            [
                "NATIVE_ROUTE",
                "NATIVE_SERVICE",
                "NATIVE_OWNER",
                "NATIVE_OWNER",
                "NATIVE_SERVICE",
            ]
        );
    }
}
