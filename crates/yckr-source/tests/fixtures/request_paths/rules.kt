@OptIn(ExperimentalStdlibApi::class)
object RequestPathRules {
    fun written(kind: String, text: String): String {
        val answer = if (kind == "path") Behaviors.writtenPath(text) else Behaviors.writtenValue(text)
        return answer?.encodeToByteArray()?.toHexString() ?: "refused"
    }
    fun check(kind: String, text: String, expected: String) {
        val answer = written(kind, text)
        if (answer != expected) error("$kind $text: $answer")
    }
    fun run() {
        val lines = java.io.File("table.txt").readLines()
        for (line in lines) {
            val (kind, text, expected) = line.split("\t")
            check(kind, text.hexToByteArray().decodeToString(), expected)
        }
        check("path", "/\ud800", "refused")
        check("value", "\ud800", "refused")
        val exchange = Behaviors.Exchange("server", "GET", "/a/{name}", pathVariables = listOf("name" to 0))
        check(exchange.filled(arrayOf("100% \u00e9")).path == "/a/100%25%20%C3%A9")
        println("request path rules passed: ${lines.size}")
    }
}

fun main() = RequestPathRules.run()
