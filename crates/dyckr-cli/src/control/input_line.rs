#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InputLine {
    Text(String),
    TooLong,
    Ended,
}
