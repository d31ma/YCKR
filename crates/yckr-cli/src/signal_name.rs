#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SignalName {
    #[cfg(unix)]
    SigInt,
    #[cfg(unix)]
    SigTerm,
    #[cfg(windows)]
    CtrlC,
    #[cfg(windows)]
    CtrlBreak,
    #[cfg(windows)]
    CtrlClose,
    #[cfg(windows)]
    CtrlLogoff,
    #[cfg(windows)]
    CtrlShutdown,
}

impl SignalName {
    pub(crate) const fn as_str(self) -> &'static str {
        Self::name_of(self)
    }

    const fn name_of(signal: Self) -> &'static str {
        match signal {
            #[cfg(unix)]
            Self::SigInt => "SIGINT",
            #[cfg(unix)]
            Self::SigTerm => "SIGTERM",
            #[cfg(windows)]
            Self::CtrlC => "CTRL_C",
            #[cfg(windows)]
            Self::CtrlBreak => "CTRL_BREAK",
            #[cfg(windows)]
            Self::CtrlClose => "CTRL_CLOSE",
            #[cfg(windows)]
            Self::CtrlLogoff => "CTRL_LOGOFF",
            #[cfg(windows)]
            Self::CtrlShutdown => "CTRL_SHUTDOWN",
        }
    }

    pub(crate) const fn code(self) -> i32 {
        Self::number_of(self)
    }

    const fn number_of(signal: Self) -> i32 {
        match signal {
            #[cfg(unix)]
            Self::SigInt => 2,
            #[cfg(unix)]
            Self::SigTerm => 15,
            #[cfg(windows)]
            Self::CtrlC => 0,
            #[cfg(windows)]
            Self::CtrlBreak => 1,
            #[cfg(windows)]
            Self::CtrlClose => 2,
            #[cfg(windows)]
            Self::CtrlLogoff => 5,
            #[cfg(windows)]
            Self::CtrlShutdown => 6,
        }
    }

    pub(crate) const fn forced_exit_code(self) -> i32 {
        Self::forced_exit_of(self)
    }

    const fn forced_exit_of(signal: Self) -> i32 {
        match signal {
            #[cfg(unix)]
            Self::SigInt => 130,
            #[cfg(unix)]
            Self::SigTerm => 143,
            #[cfg(windows)]
            Self::CtrlC => 130,
            #[cfg(windows)]
            Self::CtrlBreak => 131,
            #[cfg(windows)]
            Self::CtrlClose | Self::CtrlLogoff | Self::CtrlShutdown => 130,
        }
    }
}
