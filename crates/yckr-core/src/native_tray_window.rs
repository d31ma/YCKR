use crate::config_failure::config_failure;
use crate::failure::Failure;
use crate::native_route_index::NativeRouteIndex;
use crate::routing::RoutePath;
use crate::valid_route::valid_route;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct NativeTrayWindow {
    pub page: String,
    #[serde(default = "NativeTrayWindow::default_width")]
    pub width: u32,
    #[serde(default = "NativeTrayWindow::default_height")]
    pub height: u32,
    #[serde(default = "NativeTrayWindow::default_close_on_blur")]
    pub close_on_blur: bool,
    #[serde(default)]
    pub material: crate::native_tray_material::NativeTrayMaterial,
}

impl NativeTrayWindow {
    const DEFAULT_WIDTH: u32 = 360;
    const DEFAULT_HEIGHT: u32 = 480;
    const MIN_EDGE: u32 = 64;
    const MAX_EDGE: u32 = 4_096;
    const REFUSED_IN_PAGE: [char; 4] = ['?', '#', '{', '}'];

    pub fn validate(&self) -> Result<(), Failure> {
        self.require_page()?;
        self.require_size()
    }

    pub fn validate_for(&self, index: &NativeRouteIndex) -> Result<(), Failure> {
        self.is_page_of(index)
            .then_some(())
            .ok_or_else(|| self.unknown_page(index))
    }

    const fn default_width() -> u32 {
        Self::DEFAULT_WIDTH
    }

    const fn default_height() -> u32 {
        Self::DEFAULT_HEIGHT
    }

    const fn default_close_on_blur() -> bool {
        true
    }

    fn is_page_of(&self, index: &NativeRouteIndex) -> bool {
        index.routes.iter().any(|entry| entry.route == self.page)
    }

    fn unknown_page(&self, index: &NativeRouteIndex) -> Failure {
        config_failure(&format!(
            "Manifest tac.application.tray.window.page '{}' is not a page of this application. Use the route of one of its pages, such as {}.",
            self.page, index.entry_route
        ))
    }

    fn require_page(&self) -> Result<(), Failure> {
        self.is_plain_route().then_some(()).ok_or_else(|| {
            config_failure(
                "Manifest tac.application.tray.window.page must be the route of a page, such as /meters: it starts with / and has no variable, '?' or '#'.",
            )
        })
    }

    fn is_plain_route(&self) -> bool {
        [
            valid_route(&self.page),
            RoutePath::parameter_names(&self.page).is_empty(),
            !self.page.contains(Self::REFUSED_IN_PAGE),
            !self.page.contains(char::is_control),
        ] == [true; 4]
    }

    fn require_size(&self) -> Result<(), Failure> {
        [self.width, self.height]
            .iter()
            .all(Self::is_edge_in_range)
            .then_some(())
            .ok_or_else(Self::size_out_of_range)
    }

    fn is_edge_in_range(edge: &u32) -> bool {
        (Self::MIN_EDGE..=Self::MAX_EDGE).contains(edge)
    }

    fn size_out_of_range() -> Failure {
        config_failure(&format!(
            "Manifest tac.application.tray.window width and height must be whole numbers from {} to {}, such as {} and {}.",
            Self::MIN_EDGE,
            Self::MAX_EDGE,
            Self::DEFAULT_WIDTH,
            Self::DEFAULT_HEIGHT
        ))
    }
}
