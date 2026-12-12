use crate::running_groups::RunningGroups;

pub struct RunningGroup {
    leader: Option<u32>,
}

impl RunningGroup {
    pub(crate) fn enter(leader: Option<u32>) -> Self {
        leader.into_iter().for_each(RunningGroups::enter);
        Self { leader }
    }
}

impl Drop for RunningGroup {
    fn drop(&mut self) {
        self.leader.into_iter().for_each(RunningGroups::leave);
    }
}
