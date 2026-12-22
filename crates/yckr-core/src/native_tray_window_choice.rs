use crate::native_tray_window::NativeTrayWindow;
use crate::native_tray_window_choice_visitor::NativeTrayWindowChoiceVisitor;
use serde::{Deserialize, Deserializer};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NativeTrayWindowChoice {
    Own(NativeTrayWindow),
    Shared,
}

impl<'de> Deserialize<'de> for NativeTrayWindowChoice {
    fn deserialize<Source: Deserializer<'de>>(source: Source) -> Result<Self, Source::Error> {
        source.deserialize_any(NativeTrayWindowChoiceVisitor)
    }
}

impl NativeTrayWindowChoice {
    pub const fn own(&self) -> Option<&NativeTrayWindow> {
        Self::own_of(self)
    }

    const fn own_of(choice: &Self) -> Option<&NativeTrayWindow> {
        match choice {
            Self::Own(window) => Some(window),
            Self::Shared => None,
        }
    }
}
