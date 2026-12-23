use std::path::Path;

use yckr_core::machine_config::MachineConfig;

pub struct MachineEngine;

impl MachineEngine {
    pub fn path<'config>(engine: &str, machine: &'config MachineConfig) -> Option<&'config Path> {
        match engine {
            "kwyckr" => machine.kwyckr_engine(),
            "kyckr" => machine.kyckr_engine(),
            "byckr" => machine.byckr_engine(),
            _ => None,
        }
    }

    pub fn setting(engine: &str) -> String {
        format!("engines.{engine} in {}", MachineConfig::SHOWN_PATH)
    }
}
