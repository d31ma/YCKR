use crate::config_failure::config_failure;
use crate::failure::Failure;
use crate::native_menu_config::NativeMenuConfig;
use crate::native_menu_entry::NativeMenuEntry;
use crate::native_tray::NativeTray;
use crate::native_trays_visitor::NativeTraysVisitor;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NativeTrays {
    pub items: Vec<NativeTray>,
    listed: bool,
}

impl<'de> Deserialize<'de> for NativeTrays {
    fn deserialize<Source: Deserializer<'de>>(source: Source) -> Result<Self, Source::Error> {
        source.deserialize_any(NativeTraysVisitor)
    }
}

impl NativeTrays {
    const MAX_TRAYS: usize = 16;

    pub fn validate(&self, menus: &NativeMenuConfig) -> Result<(), Failure> {
        self.require_count()?;
        self.require_every_id()?;
        self.items
            .iter()
            .try_for_each(|tray| tray.validate(menus))?;
        self.require_unique_ids()?;
        self.require_menu_count()?;
        self.require_unique_menu_ids()
    }

    pub fn menu_items(&self) -> Vec<NativeMenuEntry> {
        self.items
            .iter()
            .flat_map(|tray| tray.items.clone())
            .collect()
    }

    pub(crate) const fn list(items: Vec<NativeTray>) -> Self {
        Self {
            items,
            listed: true,
        }
    }

    pub(crate) fn single(tray: NativeTray) -> Self {
        Self {
            items: vec![tray],
            listed: false,
        }
    }

    fn require_count(&self) -> Result<(), Failure> {
        [
            !self.listed,
            (1..=Self::MAX_TRAYS).contains(&self.items.len()),
        ]
        .contains(&true)
        .then_some(())
        .ok_or_else(|| {
            config_failure(
                "Manifest tac.application.tray must be one item or a list of 1 to 16 items.",
            )
        })
    }

    fn require_every_id(&self) -> Result<(), Failure> {
        [
            !self.listed,
            self.items.iter().all(|tray| tray.id.is_some()),
        ]
        .contains(&true)
        .then_some(())
        .ok_or_else(|| {
            config_failure("Manifest tac.application.tray is a list, so every item in it needs its own id, such as \"processor\".")
        })
    }

    fn require_unique_ids(&self) -> Result<(), Failure> {
        Self::repeated(self.items.iter().filter_map(|tray| tray.id.as_deref()))
            .map_or(Ok(()), |id| {
                Err(config_failure(&format!(
                    "Manifest tac.application.tray has more than one item with the id '{id}'. Give every item its own id."
                )))
            })
    }

    fn require_menu_count(&self) -> Result<(), Failure> {
        let count = self
            .items
            .iter()
            .map(|tray| tray.items.len())
            .sum::<usize>();
        (count <= NativeTray::MAX_ITEMS).then_some(()).ok_or_else(|| {
            config_failure("The menus of all tac.application.tray items together may declare at most 32 items.")
        })
    }

    fn require_unique_menu_ids(&self) -> Result<(), Failure> {
        let entries = self.items.iter().flat_map(|tray| &tray.items);
        Self::repeated(entries.map(|entry| entry.id.as_str())).map_or(Ok(()), |id| {
            Err(config_failure(&format!(
                "Two tray menus have an item with the id '{id}'. Menu item ids must be unique across all tray menus."
            )))
        })
    }

    fn repeated<'a>(mut ids: impl Iterator<Item = &'a str>) -> Option<&'a str> {
        let mut known = BTreeSet::new();
        ids.find(|id| !known.insert(*id))
    }
}
