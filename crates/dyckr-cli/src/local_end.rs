use std::time::Duration;

pub enum LocalEnd {
    Stop(Duration),
    Ended(String),
}
