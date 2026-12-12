use std::process::ExitCode;

use tokio::sync::watch;

use crate::supervised_product::SupervisedProduct;
use crate::supervision_end::SupervisionEnd;
use crate::supervisor::Supervisor;
use crate::supervisor_hooks::SupervisorHooks;

pub struct CombinedSupervisor;

impl CombinedSupervisor {
    const NOT_READY_HINT: &'static str =
        "if a kyckr backend already runs for this project, stop it, or run only `yckr --kw ...`";

    pub fn run(backend: SupervisedProduct, frontend: SupervisedProduct) -> ExitCode {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        runtime.map_or_else(
            |error| {
                eprintln!("yckr: cannot start the supervisor: {error}");
                ExitCode::from(1)
            },
            |runtime| ExitCode::from(runtime.block_on(Self::supervise(backend, frontend))),
        )
    }

    async fn supervise(backend: SupervisedProduct, frontend: SupervisedProduct) -> u8 {
        let (ready_sender, mut ready) = watch::channel(None::<String>);
        let (backend_stop, backend_stopped) = watch::channel(false);
        let (frontend_stop, frontend_stopped) = watch::channel(false);
        let backend_hooks = SupervisorHooks {
            ready: Some(ready_sender),
            stop: Some(backend_stopped),
            keep_trying: true,
        };
        let backend_run = Supervisor::new(backend, backend_hooks).supervise();
        tokio::pin!(backend_run);
        let backend_ready = tokio::select! {
            end = &mut backend_run => return Self::backend_not_ready(end),
            ready = ready.wait_for(Option::is_some) => ready.is_ok(),
        };
        if !backend_ready {
            return Self::backend_not_ready(backend_run.await);
        }
        let frontend_hooks = SupervisorHooks {
            ready: None,
            stop: Some(frontend_stopped),
            keep_trying: false,
        };
        let frontend_run = Supervisor::new(frontend, frontend_hooks).supervise();
        tokio::pin!(frontend_run);
        tokio::select! {
            end = &mut frontend_run => {
                let _ = backend_stop.send(true);
                let _ = backend_run.await;
                end.code
            }
            end = &mut backend_run => {
                let _ = frontend_stop.send(true);
                Self::after_backend_end(end.code, frontend_run.await.code)
            }
        }
    }

    fn backend_not_ready(end: SupervisionEnd) -> u8 {
        if end.stopped {
            return end.code;
        }
        eprintln!(
            "yckr: kyckr did not get ready (exit {}); {}",
            end.code,
            Self::NOT_READY_HINT
        );
        end.code.max(1)
    }

    fn after_backend_end(backend_code: u8, frontend_code: u8) -> u8 {
        if backend_code == 0 {
            return frontend_code;
        }
        backend_code
    }
}

#[cfg(test)]
mod tests {
    use super::CombinedSupervisor;

    #[test]
    fn a_failed_backend_code_wins_over_the_frontend_code() {
        assert_eq!(CombinedSupervisor::after_backend_end(3, 0), 3);
    }

    #[test]
    fn a_clean_backend_end_gives_the_frontend_code() {
        assert_eq!(CombinedSupervisor::after_backend_end(0, 7), 7);
    }
}
