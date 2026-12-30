class RequestPathRules
  def self.check(kind, text, expected)
    written = kind == "path" ? BehaviorBoundary.written_path(text) : BehaviorBoundary.written_value(text)
    answer = written.nil? ? "refused" : written.unpack1("H*")
    raise "#{kind} #{text.inspect}: #{written}" unless answer == expected
  end

  def self.run
    lines = File.readlines("table.txt", chomp: true)
    lines.each do |line|
      kind, text, expected = line.split("\t", -1)
      check(kind, [text].pack("H*").force_encoding("UTF-8"), expected)
    end
    check("path", "/\xff", "refused")
    check("value", "\xff", "refused")
    policy = { "path" => "/a/{name}", "pathVariables" => { "name" => 0 } }
    raise "filled path" unless BehaviorBoundary.exchange_path(policy, ["100% \u00e9"]) == "/a/100%25%20%C3%A9"
    puts "request path rules passed: #{lines.size}"
  end
end

RequestPathRules.run
