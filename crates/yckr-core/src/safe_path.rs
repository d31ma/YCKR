const PATH_BYTES: usize = 2048;
const VALUE_BYTES: usize = 256;
const PATH_MARKS: &[u8] = b"-._~!$&'()*+,;=:@/%";
const VALUE_MARKS: &[u8] = b"-._~";

pub fn safe_path(path: &str) -> bool {
    written_path(path).is_some()
}

pub fn written_path(path: &str) -> Option<String> {
    let rooted = path.starts_with('/') && !path.starts_with("//");
    let plain = path.len() <= PATH_BYTES && !holds_refused_byte(path, b"\\?#");
    (rooted && plain && path.split('/').all(is_safe_part))
        .then(|| percent_written(path, PATH_MARKS))
}

pub fn written_value(value: &str) -> Option<String> {
    let bounded = !value.is_empty() && value.len() <= VALUE_BYTES;
    (bounded && is_safe_text(value)).then(|| percent_written(value, VALUE_MARKS))
}

pub fn decode_path(path: &str) -> Option<String> {
    let mut bytes = path.bytes();
    let mut output = Vec::with_capacity(path.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            output.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            output.push(byte);
        }
    }
    String::from_utf8(output).ok()
}

fn is_safe_part(part: &str) -> bool {
    decode_path(part).is_some_and(|decoded| is_safe_text(&decoded))
}

fn is_safe_text(text: &str) -> bool {
    !matches!(text, "." | "..") && !holds_refused_byte(text, b"/\\")
}

fn holds_refused_byte(text: &str, refused: &[u8]) -> bool {
    text.bytes()
        .any(|byte| byte.is_ascii_control() || refused.contains(&byte))
}

fn percent_written(text: &str, marks: &[u8]) -> String {
    text.bytes().map(|byte| written_byte(byte, marks)).collect()
}

fn written_byte(byte: u8, marks: &[u8]) -> String {
    if byte.is_ascii_alphanumeric() || marks.contains(&byte) {
        char::from(byte).to_string()
    } else {
        format!("%{byte:02X}")
    }
}
