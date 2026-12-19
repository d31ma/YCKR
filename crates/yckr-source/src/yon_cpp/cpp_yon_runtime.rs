use crate::tac_cpp::CppPrelude;

pub struct CppYonRuntime;

impl CppYonRuntime {
    const HOST_STORAGE: &'static str = include_str!("yckr/yon_host_storage.hpp");
    const HOST: &'static str = include_str!("yckr/yon_host.hpp");
    const TEST_HOST: &'static str = include_str!("yckr/yon_test_host.hpp");
    const FAKES: &'static str = include_str!("yckr/yon_fakes.hpp");
    const LOG: &'static str = include_str!("yckr/yon_log.hpp");
    const PIECES: &'static [&'static str] = &[
        include_str!("yckr/yon_text.hpp"),
        include_str!("yckr/yon_frame.hpp"),
        include_str!("yckr/yon_request.hpp"),
        include_str!("yckr/yon_answer.hpp"),
        include_str!("yckr/yon_events.hpp"),
        include_str!("yckr/yon_delivery.hpp"),
        include_str!("yckr/yon_needs.hpp"),
        include_str!("yckr/yon_frames.hpp"),
        include_str!("yckr/yon_stream.hpp"),
        include_str!("yckr/yon_socket.hpp"),
        include_str!("yckr/yon_gateway.hpp"),
        include_str!("yckr/yon_relay.hpp"),
        include_str!("yckr/yon_main.hpp"),
        include_str!("yckr/yon_application.hpp"),
        include_str!("yckr/yon_storage.hpp"),
        include_str!("yckr/yon_remote.hpp"),
    ];

    pub fn source() -> String {
        Self::composed(Self::HOST, "")
    }

    pub fn tested() -> String {
        let harness = format!("{}{}", CppPrelude::test_harness(), Self::FAKES);
        Self::composed(Self::TEST_HOST, &harness)
    }

    fn composed(host: &str, harness: &str) -> String {
        format!(
            "{}{}{}{host}{}{}{}{}{harness}",
            CppPrelude::yon(),
            CppPrelude::MEMORY_ENTITIES,
            Self::HOST_STORAGE,
            CppPrelude::context(),
            Self::LOG,
            Self::PIECES.concat(),
            CppPrelude::services()
        )
    }
}
