use crate::shutdown::{StderrEvents, write_events};
use serde_json::Value;

#[must_use]
pub struct SignalsAnnouncement {
    events: Vec<Value>,
}

impl SignalsAnnouncement {
    pub(crate) const fn new(events: Vec<Value>) -> Self {
        Self { events }
    }

    pub fn announce(self) {
        write_events(&StderrEvents, &self.events);
    }
}
