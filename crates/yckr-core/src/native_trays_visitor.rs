use crate::native_tray::NativeTray;
use crate::native_trays::NativeTrays;
use serde::Deserialize;
use serde::de::value::{MapAccessDeserializer, SeqAccessDeserializer};
use serde::de::{Error, MapAccess, SeqAccess, Visitor};
use std::fmt;

pub(crate) struct NativeTraysVisitor;

impl<'de> Visitor<'de> for NativeTraysVisitor {
    type Value = NativeTrays;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("one tray item or a list of tray items")
    }

    fn visit_unit<Problem: Error>(self) -> Result<NativeTrays, Problem> {
        Ok(NativeTrays::default())
    }

    fn visit_map<Source: MapAccess<'de>>(
        self,
        object: Source,
    ) -> Result<NativeTrays, Source::Error> {
        NativeTray::deserialize(MapAccessDeserializer::new(object)).map(NativeTrays::single)
    }

    fn visit_seq<Source: SeqAccess<'de>>(
        self,
        sequence: Source,
    ) -> Result<NativeTrays, Source::Error> {
        Vec::deserialize(SeqAccessDeserializer::new(sequence)).map(NativeTrays::list)
    }
}
