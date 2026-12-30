public static class RequestPathRules {
    private static string Written(string kind, string text) {
        string answer = kind == "path" ? BehaviorContext.WrittenPath(text) : BehaviorContext.WrittenValue(text);
        return answer == null ? "refused" : System.Convert.ToHexString(System.Text.Encoding.UTF8.GetBytes(answer)).ToLowerInvariant();
    }
    private static void Check(string kind, string text, string expected) {
        string answer = Written(kind, text);
        if (answer != expected) throw new System.InvalidOperationException(kind + " " + text + ": " + answer);
    }
    public static void Main() {
        string[] lines = System.IO.File.ReadAllLines("table.txt");
        foreach (string line in lines) {
            string[] fields = line.Split('\t');
            Check(fields[0], System.Text.Encoding.UTF8.GetString(System.Convert.FromHexString(fields[1])), fields[2]);
        }
        Check("path", "/\ud800", "refused");
        Check("value", "\ud800", "refused");
        System.Console.WriteLine("request path rules passed: " + lines.Length);
    }
}
