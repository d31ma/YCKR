#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StopEnd {
    Ended,
    KilledAfterWait,
    CutShort,
}
