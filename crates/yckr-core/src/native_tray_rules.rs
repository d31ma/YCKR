use crate::config_failure::config_failure;
use crate::failure::Failure;
use crate::native_tray::NativeTray;
use crate::native_tray_window::NativeTrayWindow;

pub(crate) struct NativeTrayRules;

impl NativeTrayRules {
    const QUIT: &'static str = "quit";

    pub(crate) fn validate(
        trays: &[NativeTray],
        shared: Option<&NativeTrayWindow>,
        grants: &[String],
    ) -> Result<(), Failure> {
        Self::require_shared_window(trays, shared)?;
        Self::require_shared_use(trays, shared)?;
        shared.map_or(Ok(()), NativeTrayWindow::validate)?;
        Self::require_ways_out(trays, Self::has_quit(grants))
    }

    fn has_quit(grants: &[String]) -> bool {
        grants.iter().any(|grant| grant == Self::QUIT)
    }

    fn require_ways_out(trays: &[NativeTray], quit: bool) -> Result<(), Failure> {
        trays
            .iter()
            .filter(|tray| !tray.menu)
            .try_for_each(|tray| Self::require_way_out(tray, quit))
    }

    fn require_shared_window(
        trays: &[NativeTray],
        shared: Option<&NativeTrayWindow>,
    ) -> Result<(), Failure> {
        let missing = shared.is_none() & trays.iter().any(NativeTray::uses_shared_window);
        (!missing).then_some(()).ok_or_else(|| {
            config_failure(
                "A tray item uses the shared tray window, but tac.application.trayWindow is missing. Declare it, such as \"trayWindow\": { \"page\": \"/\" }.",
            )
        })
    }

    fn require_shared_use(
        trays: &[NativeTray],
        shared: Option<&NativeTrayWindow>,
    ) -> Result<(), Failure> {
        let unused = shared.is_some() & !trays.iter().any(NativeTray::uses_shared_window);
        (!unused).then_some(()).ok_or_else(|| {
            config_failure(
                "No tray item uses tac.application.trayWindow. Set \"window\": \"shared\" on an item, or remove trayWindow.",
            )
        })
    }

    fn require_way_out(tray: &NativeTray, quit: bool) -> Result<(), Failure> {
        let problem = [
            (!quit, "needs the quit grant: add \"quit\" to tac.nativeCapabilities and put a Quit control in the tray page"),
            (!tray.has_window(), "needs a tray window, so the page can offer the way out"),
            (!tray.items.is_empty(), "cannot declare items, because the item has no menu"),
        ]
        .into_iter()
        .find_map(|(failed, text)| failed.then_some(text));
        problem.map_or(Ok(()), |text| {
            Err(config_failure(&format!(
                "Tray item '{}' with \"menu\": false {text}.",
                tray.id.as_deref().unwrap_or("tray")
            )))
        })
    }
}
