RequestPathRules = {}

function RequestPathRules.decoded(hexadecimal)
  return (hexadecimal:gsub("%x%x", function(digits) return string.char(tonumber(digits, 16)) end))
end

function RequestPathRules.check(kind, text, expected)
  local write = kind == "path" and BehaviorExchange.written_path or BehaviorExchange.written_value
  assert(write(text) == expected, kind .. " " .. text .. ": " .. tostring(write(text)))
end

function RequestPathRules.run()
  local count = 0
  for line in io.lines("table.txt") do
    local kind, text, expected = line:match("^(%a+)\t(%x*)\t(%w*)$")
    local written = expected ~= "refused" and RequestPathRules.decoded(expected) or nil
    RequestPathRules.check(kind, RequestPathRules.decoded(text), written)
    count = count + 1
  end
  RequestPathRules.check("path", "/\xff", nil)
  RequestPathRules.check("value", "\xff", nil)
  local policy = { path = "/a/{name}", pathVariables = { name = 0 } }
  assert(BehaviorExchange.path(policy, { "100% é" }) == "/a/100%25%20%C3%A9")
  print("request path rules passed: " .. count)
end

RequestPathRules.run()
