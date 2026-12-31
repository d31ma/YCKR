use crate::language_program::LanguageProgram;

pub struct LanguageTools;

impl LanguageTools {
    const PROBES: [(&str, &str); 13] = [
        ("clang++", "--version"),
        ("dart", "--version"),
        ("dotnet", "--version"),
        ("go", "version"),
        ("java", "-version"),
        ("kotlinc", "-version"),
        ("lua", "-v"),
        ("node", "--version"),
        ("php", "--version"),
        ("python3", "--version"),
        ("ruby", "--version"),
        ("rustc", "--version"),
        ("swiftc", "--version"),
    ];

    pub fn is_available(tool: &str) -> bool {
        Self::PROBES
            .iter()
            .find(|(name, _)| *name == tool)
            .is_some_and(|(name, version)| LanguageProgram::answers(name, version))
    }

    pub fn missing() -> Vec<&'static str> {
        Self::PROBES
            .iter()
            .filter(|(name, version)| !LanguageProgram::answers(name, version))
            .map(|(name, _)| *name)
            .collect()
    }

    pub fn summary(missing: &[&str]) -> String {
        format!(
            "language tools: {} found, {} missing [{}]",
            Self::PROBES.len() - missing.len(),
            missing.len(),
            missing.join(", ")
        )
    }
}
