use super::WorkerCase;
use super::managed_worker::ManagedWorker;

pub(super) struct VoidWorker {
    pub(super) worker: ManagedWorker,
    pub(super) direct: &'static str,
    pub(super) listening: &'static str,
}

impl VoidWorker {
    const VALUES: [&'static str; 2] = ["return container.", "var result = c."];

    fn assert_answers_nothing(program: &str, call: &str) {
        WorkerCase::assert_calls(program, call);
        for value in Self::VALUES {
            assert!(!program.contains(value), "{value}\n{program}");
        }
    }

    pub(super) fn assert_answers_nothing_after_the_call(&self) {
        let [parameters, _] = self.worker.without_an_input[0];
        for marker in self.worker.markers {
            let direct = self.worker.program(marker, parameters, "");
            let listening = self
                .worker
                .program(marker, parameters, self.worker.listener);
            Self::assert_answers_nothing(&direct, self.direct);
            Self::assert_answers_nothing(&listening, self.listening);
        }
    }
}
