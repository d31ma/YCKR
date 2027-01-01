use super::WorkerCase;

pub(super) struct ManagedWorker {
    pub(super) extension: &'static str,
    pub(super) model: &'static str,
    pub(super) service: &'static str,
    pub(super) listener: &'static str,
    pub(super) worker: &'static str,
    pub(super) markers: [&'static str; 2],
    pub(super) model_only: [&'static str; 2],
    pub(super) request_and_model: [&'static str; 2],
    pub(super) without_an_input: [[&'static str; 2]; 2],
    pub(super) timed: &'static str,
    pub(super) drain: &'static str,
}

impl ManagedWorker {
    const LISTENER: &'static str = "LISTENER";
    const MARKER: &'static str = "MARKER";
    const PARAMETERS: &'static str = "PARAMETERS";
    const READER: &'static str = "YonModels.";

    pub(super) fn program(&self, marker: &str, parameters: &str, listener: &str) -> String {
        let worker = self
            .worker
            .replace(Self::MARKER, marker)
            .replace(Self::PARAMETERS, parameters);
        let path = |folder: &str| format!("server/{folder}.{}", self.extension);
        WorkerCase::program(
            &path("workers/mirror"),
            &worker,
            [&path("models/Mirror"), self.model],
            &[
                path("services/MirrorNamesService"),
                self.service.replace(Self::LISTENER, listener),
            ],
        )
    }

    fn call_of(program: &str) -> &str {
        program
            .lines()
            .rev()
            .find(|line| line.contains(".POST("))
            .unwrap_or_default()
    }

    pub(super) fn assert_takes_its_model(&self) {
        for [parameters, call] in [self.model_only, self.request_and_model] {
            WorkerCase::assert_calls(&self.program(self.markers[0], parameters, ""), call);
        }
    }

    pub(super) fn assert_takes_its_model_beside_a_listener(&self) {
        for [parameters, call] in [self.model_only, self.request_and_model] {
            let program = self.program(self.markers[0], parameters, self.listener);
            WorkerCase::assert_calls(&program, self.drain);
            WorkerCase::assert_calls(&program, call);
        }
    }

    pub(super) fn assert_keeps_its_call_without_an_input(&self) {
        for [parameters, call] in self.without_an_input {
            for marker in self.markers {
                let program = self.program(marker, parameters, "");
                WorkerCase::assert_calls(&program, call);
                assert!(!Self::call_of(&program).contains(Self::READER), "{program}");
            }
        }
    }

    pub(super) fn assert_takes_the_native_request_beside_a_listener(&self) {
        let [parameters, call] = self.without_an_input[0];
        for marker in self.markers {
            let program = self.program(marker, parameters, self.listener);
            WorkerCase::assert_calls(&program, self.drain);
            WorkerCase::assert_calls(&program, call);
        }
    }

    pub(super) fn assert_keeps_its_timed_call(&self) {
        let program = self.program(self.markers[1], self.model_only[0], "");
        WorkerCase::assert_calls(&program, self.timed);
    }
}
