use crate::failure::Failure;
use crate::native_menu_config::NativeMenuConfig;
use crate::native_menu_entry::NativeMenuEntry;
use crate::native_tray_window_choice::NativeTrayWindowChoice;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct NativeTray {
    #[serde(default)]
    pub id: Option<String>,
    pub icon: String,
    #[serde(default)]
    pub tooltip: Option<String>,
    #[serde(default)]
    pub template: bool,
    #[serde(default)]
    pub items: Vec<NativeMenuEntry>,
    #[serde(default)]
    pub close_hides_window: bool,
    #[serde(default)]
    pub dock: Option<bool>,
    #[serde(default)]
    pub window: Option<NativeTrayWindowChoice>,
    #[serde(default = "NativeTray::default_menu")]
    pub menu: bool,
    #[serde(default)]
    pub title_width: Option<String>,
}

impl NativeTray {
    pub(crate) const MAX_ITEMS: usize = 32;
    const MAX_TOOLTIP: usize = 127;

    pub fn validate(&self, menus: &NativeMenuConfig) -> Result<(), Failure> {
        self.require_id()?;
        self.require_icon()?;
        self.require_tooltip()?;
        self.require_title_width()?;
        self.require_count()?;
        self.items.iter().try_for_each(NativeMenuEntry::validate)?;
        self.items.iter().try_for_each(Self::require_no_shortcut)?;
        self.require_window()?;
        self.require_ids(menus)
    }

    fn require_id(&self) -> Result<(), Failure> {
        self.id
            .as_deref()
            .is_none_or(NativeMenuEntry::is_id)
            .then_some(())
            .ok_or_else(|| {
                crate::config_failure::config_failure(
                    "Manifest tac.application.tray.id must contain 1 to 64 ASCII letters, digits, '.', '_' or '-'.",
                )
            })
    }

    fn require_window(&self) -> Result<(), Failure> {
        self.own_window().map_or(
            Ok(()),
            crate::native_tray_window::NativeTrayWindow::validate,
        )
    }

    pub fn own_window(&self) -> Option<&crate::native_tray_window::NativeTrayWindow> {
        self.window.as_ref().and_then(NativeTrayWindowChoice::own)
    }

    pub fn uses_shared_window(&self) -> bool {
        self.window == Some(NativeTrayWindowChoice::Shared)
    }

    pub fn has_window(&self) -> bool {
        self.window.is_some()
    }

    const fn default_menu() -> bool {
        true
    }

    pub fn shows_dock_icon(&self) -> bool {
        self.dock.unwrap_or(true)
    }

    pub fn tooltip_or<'a>(&'a self, name: &'a str) -> &'a str {
        self.tooltip.as_deref().unwrap_or(name)
    }

    pub fn icon_path(&self) -> &str {
        self.icon.trim_start_matches('/')
    }

    fn require_icon(&self) -> Result<(), Failure> {
        let valid = [
            crate::valid_icon_source::valid_icon_source(&self.icon),
            self.icon.to_ascii_lowercase().ends_with(".png"),
            self.icon.len() <= 512,
        ] == [true; 3];
        valid.then_some(()).ok_or_else(|| {
            crate::config_failure::config_failure(
                "Manifest tac.application.tray.icon must name a PNG file in the client bundle, such as /shared/assets/tray.png.",
            )
        })
    }

    fn require_tooltip(&self) -> Result<(), Failure> {
        self.tooltip
            .as_deref()
            .is_none_or(Self::valid_tooltip)
            .then_some(())
            .ok_or_else(|| {
                crate::config_failure::config_failure(
                    "Manifest tac.application.tray.tooltip must contain 1 to 127 UTF-8 bytes without control characters.",
                )
            })
    }

    fn require_title_width(&self) -> Result<(), Failure> {
        self.title_width
            .as_deref()
            .is_none_or(Self::valid_tooltip)
            .then_some(())
            .ok_or_else(|| {
                crate::config_failure::config_failure(
                    "Manifest tac.application.tray.titleWidth must contain 1 to 127 UTF-8 bytes without control characters, such as \"100% 12.0 cores\".",
                )
            })
    }

    fn valid_tooltip(tooltip: &str) -> bool {
        [
            !tooltip.trim().is_empty(),
            tooltip.len() <= Self::MAX_TOOLTIP,
            !tooltip.chars().any(char::is_control),
        ] == [true; 3]
    }

    fn require_count(&self) -> Result<(), Failure> {
        (self.items.len() <= Self::MAX_ITEMS)
            .then_some(())
            .ok_or_else(|| {
                crate::config_failure::config_failure(
                    "Manifest tac.application.tray.items may declare at most 32 items.",
                )
            })
    }

    fn require_no_shortcut(item: &NativeMenuEntry) -> Result<(), Failure> {
        item.shortcut.is_none().then_some(()).ok_or_else(|| {
            crate::config_failure::config_failure(&format!(
                "Tray item '{}' cannot have a shortcut: a tray menu has no keyboard shortcuts.",
                item.id
            ))
        })
    }

    fn require_ids(&self, menus: &NativeMenuConfig) -> Result<(), Failure> {
        let ids = self
            .items
            .iter()
            .chain(menus.items())
            .map(|item| &item.id)
            .collect::<std::collections::BTreeSet<_>>();
        (ids.len() == self.items.len() + menus.items().count())
            .then_some(())
            .ok_or_else(|| {
                crate::config_failure::config_failure(
                    "Tray item ids must be unique and must differ from the ids of the File, View and Help menu items.",
                )
            })
    }
}
