use super::percent_text::PercentText;

pub(super) struct RestValue;

impl RestValue {
    const MAX_BYTES: usize = 1_024;
    const TOO_LONG: &'static str = "may be at most 1024 bytes long";
    const BAD_TEXT: &'static str = "must be valid percent-encoded UTF-8 text";
    const SLASH: &'static str = "may not have an encoded slash";
    const BACKSLASH: &'static str = "may not have a backslash";
    const CONTROL: &'static str = "may not have a control character";
    const EMPTY_PART: &'static str = "may not have an empty part";
    const FOLDER_STEP: &'static str = "may not have a part that is '.' or '..'";
    const DRIVE: &'static str = "may not start with a drive letter such as 'C:'";

    pub(super) fn read(raw: &str) -> Result<String, &'static str> {
        let value = Self::decoded_parts(raw)?.join("/");
        Self::check_whole(&value)?;
        Ok(value)
    }

    fn decoded_parts(raw: &str) -> Result<Vec<String>, &'static str> {
        let folder = raw.strip_suffix('/');
        let mut parts = folder
            .unwrap_or(raw)
            .split('/')
            .map(Self::decoded_part)
            .collect::<Result<Vec<String>, &'static str>>()?;
        parts.extend(folder.map(|_| String::new()));
        Ok(parts)
    }

    fn decoded_part(raw: &str) -> Result<String, &'static str> {
        let part = PercentText::decode(raw).ok_or(Self::BAD_TEXT)?;
        Self::check_part(&part)?;
        Ok(part)
    }

    fn check_part(part: &str) -> Result<(), &'static str> {
        Self::first_fault(&[
            (part.is_empty(), Self::EMPTY_PART),
            ([".", ".."].contains(&part), Self::FOLDER_STEP),
            (part.contains('/'), Self::SLASH),
            (part.contains('\\'), Self::BACKSLASH),
            (part.chars().any(char::is_control), Self::CONTROL),
        ])
    }

    fn check_whole(value: &str) -> Result<(), &'static str> {
        Self::first_fault(&[
            (value.len() > Self::MAX_BYTES, Self::TOO_LONG),
            (Self::starts_with_drive(value.as_bytes()), Self::DRIVE),
        ])
    }

    fn first_fault(checks: &[(bool, &'static str)]) -> Result<(), &'static str> {
        checks
            .iter()
            .find(|(found, _)| *found)
            .map_or(Ok(()), |(_, reason)| Err(*reason))
    }

    const fn starts_with_drive(value: &[u8]) -> bool {
        matches!(value, [letter, b':', ..] if letter.is_ascii_alphabetic())
    }
}
