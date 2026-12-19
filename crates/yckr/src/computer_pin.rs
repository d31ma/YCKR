use std::path::Path;

use yckr_core::machine_config::MachineConfig;

use crate::pin_file::{PinFile, PinSearch};

pub struct ComputerPin;

impl ComputerPin {
    pub const FLAG: &'static str = "h";
    pub const SHOWN_PATH: &'static str = "~/.yckr/yckr.lock";

    pub fn owns(flag: &str) -> bool {
        flag == Self::FLAG
    }

    pub fn search() -> PinSearch {
        MachineConfig::folder().map_or_else(PinSearch::nowhere, |folder| Self::search_in(&folder))
    }

    pub fn project_refusal() -> String {
        format!(
            "{flag} belongs to the computer, not to a project. Remove it from this file, and set it in {} ([engines] {flag} = \"<version>\")",
            Self::SHOWN_PATH,
            flag = Self::FLAG
        )
    }

    fn search_in(folder: &Path) -> PinSearch {
        let file = folder.join(PinFile::FILE_NAME);
        PinSearch {
            file: file.is_file().then_some(file),
            looked_in: vec![folder.to_path_buf()],
        }
    }
}
