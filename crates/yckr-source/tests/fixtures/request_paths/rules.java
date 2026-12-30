final class RequestPathRules {
    static String written(String kind, String text) {
        String answer = kind.equals("path") ? Behaviors.writtenPath(text) : Behaviors.writtenValue(text);
        return answer == null ? "refused" : java.util.HexFormat.of().formatHex(answer.getBytes(java.nio.charset.StandardCharsets.UTF_8));
    }
    static void check(String kind, String text, String expected) {
        String answer = written(kind, text);
        if (!answer.equals(expected)) throw new IllegalStateException(kind + " " + text + ": " + answer);
    }
    public static void main(String[] arguments) throws Exception {
        java.util.List<String> lines = java.nio.file.Files.readAllLines(java.nio.file.Path.of("table.txt"));
        for (String line : lines) {
            String[] fields = line.split("\t", -1);
            check(fields[0], new String(java.util.HexFormat.of().parseHex(fields[1]), java.nio.charset.StandardCharsets.UTF_8), fields[2]);
        }
        check("path", "/\ud800", "refused");
        check("value", "\ud800", "refused");
        Behaviors.Exchange exchange = new Behaviors.Exchange("server", "GET", "/a/{name}", new Object[0][], new Object[0][], -1, new Object[][]{{"name", 0}});
        Object path = Behaviors.Context.request(java.util.Map.of(), exchange.filled(new Object[]{"100% \u00e9"})).get("path");
        if (!"/a/100%25%20%C3%A9".equals(path)) throw new IllegalStateException("filled path: " + path);
        System.out.println("request path rules passed: " + lines.size());
    }
}
