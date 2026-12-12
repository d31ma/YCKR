use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

pub struct RunningGroups {
    leaders: Mutex<BTreeSet<u32>>,
}

impl RunningGroups {
    pub fn end_all() {
        let leaders = Self::shared().leader_set().clone();
        Self::end_each(leaders);
    }

    pub(crate) fn enter(leader: u32) {
        let _added = Self::shared().leader_set().insert(leader);
    }

    pub(crate) fn leave(leader: u32) {
        let _removed = Self::shared().leader_set().remove(&leader);
    }

    fn shared() -> &'static Self {
        static SHARED: OnceLock<RunningGroups> = OnceLock::new();
        SHARED.get_or_init(|| Self {
            leaders: Mutex::new(BTreeSet::new()),
        })
    }

    fn leader_set(&self) -> MutexGuard<'_, BTreeSet<u32>> {
        self.leaders.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn end_each(leaders: BTreeSet<u32>) {
        for leader in leaders {
            Self::end(leader);
        }
    }

    #[cfg(unix)]
    fn end(leader: u32) {
        let group = format!("-{leader}");
        let _ended = std::process::Command::new("kill")
            .args(["-KILL", "--", &group])
            .status();
    }

    #[cfg(not(unix))]
    fn end(_leader: u32) {}
}

#[cfg(all(test, unix))]
mod tests {
    use super::RunningGroups;
    use crate::running_group::RunningGroup;
    use std::os::unix::process::CommandExt as _;
    use std::time::{Duration, Instant};

    const END_BOUND: Duration = Duration::from_secs(5);

    fn sleeping_group() -> std::process::Child {
        std::process::Command::new("sleep")
            .arg("30")
            .process_group(0)
            .spawn()
            .expect("sleep starts")
    }

    #[test]
    fn a_running_group_is_known_until_it_is_dropped() {
        let mut child = sleeping_group();
        let leader = child.id();
        let running = RunningGroup::enter(Some(leader));
        let known = RunningGroups::shared().leader_set().contains(&leader);
        drop(running);
        let forgotten = !RunningGroups::shared().leader_set().contains(&leader);
        RunningGroups::end(leader);
        let _waited = child.wait();
        assert_eq!((known, forgotten), (true, true));
    }

    #[test]
    fn ending_a_group_ends_its_leader_at_once() {
        let mut child = sleeping_group();
        let started = Instant::now();
        RunningGroups::end(child.id());
        let status = child.wait().expect("sleep is waited for");
        assert!(!status.success());
        assert!(started.elapsed() < END_BOUND, "{:?}", started.elapsed());
    }

    #[test]
    fn ending_all_groups_ends_every_running_group() {
        let mut child = sleeping_group();
        let _running = RunningGroup::enter(Some(child.id()));
        let started = Instant::now();
        RunningGroups::end_all();
        let status = child.wait().expect("sleep is waited for");
        assert!(!status.success());
        assert!(started.elapsed() < END_BOUND, "{:?}", started.elapsed());
    }
}
