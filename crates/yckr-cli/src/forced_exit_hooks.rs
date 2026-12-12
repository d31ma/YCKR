use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

pub struct ForcedExitHooks {
    hooks: Mutex<Vec<fn()>>,
}

impl ForcedExitHooks {
    pub fn add(hook: fn()) {
        Self::shared().hook_list().push(hook);
    }

    pub(crate) fn run_all() {
        let hooks = Self::shared().hook_list().clone();
        Self::call_each(hooks);
    }

    fn call_each(hooks: Vec<fn()>) {
        for hook in hooks {
            hook();
        }
    }

    fn shared() -> &'static Self {
        static SHARED: OnceLock<ForcedExitHooks> = OnceLock::new();
        SHARED.get_or_init(|| Self {
            hooks: Mutex::new(Vec::new()),
        })
    }

    fn hook_list(&self) -> MutexGuard<'_, Vec<fn()>> {
        self.hooks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::ForcedExitHooks;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static CALLS: AtomicUsize = AtomicUsize::new(0);

    fn count_call() {
        CALLS.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn every_added_hook_runs_on_a_forced_exit() {
        ForcedExitHooks::add(count_call);
        ForcedExitHooks::run_all();
        assert!(CALLS.load(Ordering::SeqCst) >= 1);
    }
}
