#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SupervisionEnd {
    pub code: u8,
    pub stopped: bool,
}

impl SupervisionEnd {
    pub fn ended(code: u8) -> Self {
        Self {
            code,
            stopped: false,
        }
    }

    pub fn stopped(code: u8) -> Self {
        Self {
            code,
            stopped: true,
        }
    }
}
