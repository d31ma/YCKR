pub struct CSharpTask;

impl CSharpTask {
    const LANGUAGES: [&'static str; 2] = ["cs", "fs"];
    const NAMESPACE: &'static str = "System.Threading.Tasks.";
    const OPENINGS: [&'static str; 2] = ["Task<", "ValueTask<"];
    pub const FINISHED: &'static str = "    internal static object Finished(object result) => result;
    internal static object Finished(System.Threading.Tasks.Task running) { running.GetAwaiter().GetResult(); return null; }
    internal static object Finished<T>(System.Threading.Tasks.Task<T> running) => running.GetAwaiter().GetResult();
    internal static object Finished(System.Threading.Tasks.ValueTask running) { running.GetAwaiter().GetResult(); return null; }
    internal static object Finished<T>(System.Threading.Tasks.ValueTask<T> running) => running.GetAwaiter().GetResult();
";

    #[must_use]
    pub fn result<'a>(language: &str, written: &'a str) -> &'a str {
        let named = written.strip_prefix(Self::NAMESPACE).unwrap_or(written);
        Self::OPENINGS
            .iter()
            .filter(|_| Self::LANGUAGES.contains(&language))
            .find_map(|opening| named.strip_prefix(opening)?.strip_suffix('>'))
            .unwrap_or(written)
    }
}

#[cfg(test)]
mod tests {
    use super::CSharpTask;

    #[test]
    fn a_task_names_its_result_in_csharp_and_fsharp_only() {
        let cases = [
            ("cs", "Task<Mirror?>", "Mirror?"),
            ("cs", "System.Threading.Tasks.ValueTask<Mirror>", "Mirror"),
            ("fs", "ValueTask<Mirror option>", "Mirror option"),
            ("cs", "Task<Task<Mirror>>", "Task<Mirror>"),
            ("cs", "Task", "Task"),
            ("cs", "MyTask<Mirror>", "MyTask<Mirror>"),
            ("java", "Task<Mirror>", "Task<Mirror>"),
            ("kt", "ValueTask<Mirror>", "ValueTask<Mirror>"),
        ];
        for (language, written, expected) in cases {
            let result = CSharpTask::result(language, written);
            assert_eq!(result, expected, "{language}: {written}");
        }
    }
}
