pub struct WorkerMarker;

impl WorkerMarker {
    const ERASED: [&'static str; 2] = ["Schedule", "Job"];

    pub fn is_erased(name: &str) -> bool {
        Self::ERASED.contains(&name)
    }
}
