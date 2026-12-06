use std::convert::Infallible;
use std::str::FromStr;
use yckr_contracts::LauncherFlags;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlTransport {
    Pipes,
    Other(String),
}

impl ControlTransport {
    fn named(text: &str) -> Self {
        if text == LauncherFlags::CONTROL_PIPES {
            return Self::Pipes;
        }
        Self::Other(text.to_owned())
    }
}

impl FromStr for ControlTransport {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self::named(text))
    }
}

#[cfg(test)]
mod tests {
    use super::ControlTransport;
    use yckr_contracts::LauncherFlags;

    #[test]
    fn the_pipes_value_is_the_one_the_launcher_passes() {
        let parsed: Result<ControlTransport, _> = LauncherFlags::CONTROL_PIPES.parse();
        assert_eq!(parsed, Ok(ControlTransport::Pipes));
    }

    #[test]
    fn an_address_is_kept_as_another_value() {
        let parsed: Result<ControlTransport, _> = "127.0.0.1:4000".parse();
        assert_eq!(
            parsed,
            Ok(ControlTransport::Other(String::from("127.0.0.1:4000")))
        );
    }
}
