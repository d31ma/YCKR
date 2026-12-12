use std::time::Duration;

use crate::product_exit::ProductExit;
use crate::stop_end::StopEnd;

pub enum RunEnd {
    Stopped(StopEnd),
    Exited {
        exit: ProductExit,
        was_ready: bool,
        ran_for: Duration,
    },
    FailedStart(String),
}
