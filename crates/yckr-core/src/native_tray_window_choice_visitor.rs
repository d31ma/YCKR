use crate::native_tray_window::NativeTrayWindow;
use crate::native_tray_window_choice::NativeTrayWindowChoice;
use serde::Deserialize;
use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, MapAccess, Visitor};
use std::fmt;

pub(crate) struct NativeTrayWindowChoiceVisitor;

impl NativeTrayWindowChoiceVisitor {
    const SHARED: &'static str = "shared";
}

impl<'de> Visitor<'de> for NativeTrayWindowChoiceVisitor {
    type Value = NativeTrayWindowChoice;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a tray window object or the text \"shared\"")
    }

    fn visit_str<Problem: Error>(self, text: &str) -> Result<NativeTrayWindowChoice, Problem> {
        (text == Self::SHARED)
            .then_some(NativeTrayWindowChoice::Shared)
            .ok_or_else(|| Problem::invalid_value(serde::de::Unexpected::Str(text), &self))
    }

    fn visit_map<Source: MapAccess<'de>>(
        self,
        object: Source,
    ) -> Result<NativeTrayWindowChoice, Source::Error> {
        NativeTrayWindow::deserialize(MapAccessDeserializer::new(object))
            .map(NativeTrayWindowChoice::Own)
    }
}
