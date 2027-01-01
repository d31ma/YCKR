pub struct CSharpTask;

impl CSharpTask {
    pub const FINISHED: &'static str = "    internal static object Finished(object result) => result;
    internal static object Finished(System.Threading.Tasks.Task running) { running.GetAwaiter().GetResult(); return null; }
    internal static object Finished<T>(System.Threading.Tasks.Task<T> running) => running.GetAwaiter().GetResult();
    internal static object Finished(System.Threading.Tasks.ValueTask running) { running.GetAwaiter().GetResult(); return null; }
    internal static object Finished<T>(System.Threading.Tasks.ValueTask<T> running) => running.GetAwaiter().GetResult();
";
}
