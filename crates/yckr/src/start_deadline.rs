use tokio::time::Instant;

use crate::start_limit::StartLimit;

#[derive(Clone, Copy)]
pub struct StartDeadline {
    pub until: Instant,
    pub limit: StartLimit,
}

impl StartDeadline {
    pub fn after(started: Instant, limit: StartLimit) -> Self {
        Self {
            until: started + limit.duration(),
            limit,
        }
    }
}
