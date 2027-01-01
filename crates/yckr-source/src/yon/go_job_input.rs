use super::GoImports;
use super::route_calls::RouteCalls;
use yckr_core::plan::{ParameterSource, Plan};

pub struct GoJobInput;

impl GoJobInput {
    const PACKAGE: &'static str = "package main\n";

    pub fn imports(source: &str, plan: &Plan) -> Result<String, String> {
        GoImports::for_types(source, &Self::types(plan))
    }

    pub fn with_imports(file: &str, source: &str, plan: &Plan) -> Result<String, String> {
        let missing: String = Self::imports(source, plan)?
            .split_inclusive('\n')
            .filter(|line| !Self::holds_path(file, line))
            .collect();
        let opening = format!("{}{missing}", Self::PACKAGE);
        Ok(file.replacen(Self::PACKAGE, &opening, 1))
    }

    fn holds_path(file: &str, line: &str) -> bool {
        line.split_whitespace()
            .last()
            .is_some_and(|path| file.contains(path))
    }

    fn types(plan: &Plan) -> Vec<&str> {
        plan.routes
            .iter()
            .filter(|route| RouteCalls::takes_job_input(route))
            .flat_map(|route| &route.parameters)
            .filter(|parameter| parameter.source == ParameterSource::Body)
            .map(|parameter| parameter.type_text.as_str())
            .collect()
    }
}
