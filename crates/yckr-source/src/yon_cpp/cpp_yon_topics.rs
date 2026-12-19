use super::{CppYonGraph, CppYonProvider};
use crate::events::TopicUse;

pub struct CppYonTopics;

impl CppYonTopics {
    const START: &'static str = "#line 1 \"yckr-topics.cpp\"\n";

    pub fn source(topics: &[String]) -> String {
        let names: Vec<String> = topics.iter().map(|topic| format!("\"{topic}\"")).collect();
        format!(
            "{}inline const std::vector<std::string>& yckr::yon::YonTopics::names() {{\n    static const std::vector<std::string> names{{{}}};\n    return names;\n}}\n",
            Self::START,
            names.join(", ")
        )
    }

    pub fn used(topics: Vec<String>, graph: &CppYonGraph) -> TopicUse {
        let listeners = graph
            .providers
            .iter()
            .flat_map(|provider| Self::listening(provider, &topics))
            .collect();
        TopicUse { topics, listeners }
    }

    fn listening(provider: &CppYonProvider, topics: &[String]) -> Vec<(String, String)> {
        provider
            .hooks
            .listeners
            .iter()
            .filter(|listener| topics.contains(&listener.event))
            .map(|listener| {
                (
                    listener.event.clone(),
                    format!("{}.{}", provider.name, listener.method),
                )
            })
            .collect()
    }
}
