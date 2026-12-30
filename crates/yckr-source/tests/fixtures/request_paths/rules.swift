@main struct RequestPathRules {
    static func decoded(_ hexadecimal: Substring) -> String {
        let digits = Array(hexadecimal)
        let bytes = stride(from: 0, to: digits.count, by: 2).map { UInt8(String(digits[$0...$0 + 1]), radix: 16)! }
        return String(decoding: bytes, as: UTF8.self)
    }
    static func check(_ line: Substring) {
        let fields = line.split(separator: "\t", omittingEmptySubsequences: false)
        let text = decoded(fields[1])
        let answer = fields[0] == "path" ? BehaviorContext.writtenPath(text) : BehaviorContext.writtenValue(text)
        let expected = fields[2] == "refused" ? nil : decoded(fields[2])
        precondition(answer == expected, "\(fields[0]) \(text): \(answer ?? "refused")")
    }
    static func main() throws {
        let lines = try String(contentsOfFile: "table.txt", encoding: .utf8).split(separator: "\n")
        lines.forEach(check)
        print("request path rules passed: \(lines.count)")
    }
}
