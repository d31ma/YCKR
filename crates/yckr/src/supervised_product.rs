use std::path::PathBuf;

use crate::start_limit::StartLimit;

pub struct SupervisedProduct {
    pub name: &'static str,
    pub binary: PathBuf,
    pub arguments: Vec<String>,
    pub version: String,
    pub checksum: String,
    pub quiet: bool,
    pub restarts: bool,
    pub start_limit: StartLimit,
}
