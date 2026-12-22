use crate::config_failure::config_failure;
use crate::failure::Failure;

pub struct NativeCapabilityGrants;

impl NativeCapabilityGrants {
    const KNOWN: [&'static str; 3] = ["filePicker", "loginItem", "quit"];
    const RULE: &'static str =
        "Manifest tac.nativeCapabilities accepts filePicker, loginItem and quit, each once.";

    pub fn validate(grants: &[String]) -> Result<(), Failure> {
        Self::accepted(grants)
            .then_some(())
            .ok_or_else(|| config_failure(Self::RULE))
    }

    fn accepted(grants: &[String]) -> bool {
        grants.iter().enumerate().all(|(index, grant)| {
            Self::KNOWN.contains(&grant.as_str()) & !grants[..index].contains(grant)
        })
    }
}
