const __TACHYON_BEHAVIOR_MODULE_ID: &str = "rules";
const __TACHYON_BEHAVIOR_ENVIRONMENT: &str = "rules";

fn decoded(hexadecimal: &str) -> String {
    let bytes = (0..hexadecimal.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hexadecimal[index..index + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn check(line: &str) {
    let fields: Vec<&str> = line.split('\t').collect();
    let text = decoded(fields[1]);
    let written = match fields[0] {
        "path" => behavior_written_path(&text),
        _ => behavior_written_value(&text),
    };
    let expected = (fields[2] != "refused").then(|| decoded(fields[2]));
    assert_eq!(written, expected, "{} {text:?}", fields[0]);
}

fn check_filled_path() {
    let policy = BehaviorHttpPolicy {
        client: "server",
        method: "GET",
        path: "/a/{name}",
        query: &[],
        headers: &[],
        body: None,
        path_variables: &[("name", 0)],
    };
    let filled = behavior_exchange_path(&policy, &["100% é".into()]);
    assert_eq!(filled.ok().as_deref(), Some("/a/100%25%20%C3%A9"));
}

fn main() {
    check_filled_path();
    let table = std::fs::read_to_string("table.txt").unwrap();
    table.lines().for_each(check);
    println!("request path rules passed: {}", table.lines().count());
}
