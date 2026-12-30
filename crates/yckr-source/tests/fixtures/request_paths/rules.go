package main

import (
	"encoding/hex"
	"fmt"
	"os"
	"strings"
)

const behaviorModuleID = "rules"
const behaviorEnvironment = "rules"

func behaviorStorageHost() func(string) string {
	return nil
}

func behaviorBrowserHost() func(string) string {
	return nil
}

func decoded(text string) string {
	bytes, err := hex.DecodeString(text)
	if err != nil {
		panic(err)
	}
	return string(bytes)
}

func written(kind string, text string) string {
	write := behaviorWrittenValue
	if kind == "path" {
		write = behaviorWrittenPath
	}
	answer, accepted := write(text)
	if !accepted {
		return "refused"
	}
	return hex.EncodeToString([]byte(answer))
}

func main() {
	table, err := os.ReadFile("table.txt")
	if err != nil {
		panic(err)
	}
	lines := strings.Split(strings.TrimSuffix(string(table), "\n"), "\n")
	for _, line := range lines {
		fields := strings.Split(line, "\t")
		if written(fields[0], decoded(fields[1])) != fields[2] {
			panic(fields[0] + " " + decoded(fields[1]))
		}
	}
	if written("path", "/\xff") != "refused" || written("value", "\xff") != "refused" {
		panic("invalid text")
	}
	policy := &BehaviorHttpPolicy{Client: "server", Method: "GET", Path: "/a/{name}", PathVariables: []BehaviorArgumentName{{Name: "name", Argument: 0}}}
	filled, err := behaviorExchangePath(policy, []BehaviorValue{"100% é"})
	if err != nil {
		panic(err)
	}
	request, err := behaviorHttpRequest(filled, map[string]any{})
	if err != nil || request.Path != "/a/100%25%20%C3%A9" {
		panic("filled path")
	}
	fmt.Printf("request path rules passed: %d\n", len(lines))
}
