use std::path::Path;
use std::time::Duration;

use yckr_contracts::{
    LauncherLineFailure, ProductEvent, ProductHello, ProductState, ProductStatus,
};

use crate::product_exit::ProductExit;
use crate::version_line::VersionLine;

pub struct StatusLines {
    product: String,
    quiet: bool,
    label: String,
    state: Option<ProductState>,
    silent: bool,
    linked: Option<bool>,
}

impl StatusLines {
    const MILLISECONDS_PER_SECOND: f64 = 1_000.0;

    pub fn new(product: &str, quiet: bool) -> Self {
        Self {
            product: product.to_owned(),
            quiet,
            label: product.to_owned(),
            state: None,
            silent: false,
            linked: None,
        }
    }

    pub fn running(&self, version: &str, checksum: &str, binary: &Path) {
        self.routine(VersionLine::text(&self.product, version, checksum, binary));
    }

    pub fn hello(&mut self, hello: &ProductHello) {
        self.label = Self::label_of(hello);
        self.state = None;
        self.linked = None;
    }

    pub fn event(&mut self, event: &ProductEvent) {
        self.state_changed(event.state, event.address.as_deref());
    }

    pub fn status(&mut self, status: &ProductStatus) {
        self.answering_again();
        self.state_changed(status.state, status.address.as_deref());
        self.link_changed(status);
    }

    pub fn silent(&mut self) {
        self.report_silence();
    }

    pub fn closed(&mut self) {
        self.failure(format!("yckr: {} closed its control link", self.product));
    }

    pub fn broken(&self, failure: &LauncherLineFailure) {
        self.failure(format!("yckr: {}: {}", self.product, failure.message));
    }

    pub fn restart(&self, exit: ProductExit, delay: Duration) {
        self.failure(format!(
            "yckr: {} exited (exit {}), retry in {} s",
            self.product,
            exit.code,
            Self::seconds(delay)
        ));
    }

    pub fn give_up(&self, exit: ProductExit) {
        self.failure(format!(
            "yckr: {} exited (exit {}) 5 times within 60 s; giving up",
            self.product, exit.code
        ));
    }

    pub fn killed(&self, wait: Duration) {
        self.failure(format!(
            "yckr: {} did not stop within {} s; it was killed",
            self.product,
            Self::seconds(wait)
        ));
    }

    pub fn failure(&self, text: String) {
        eprintln!("{text}");
    }

    fn routine(&self, text: String) {
        if !self.quiet {
            eprintln!("{text}");
        }
    }

    fn label_of(hello: &ProductHello) -> String {
        let name = hello.product.name.text();
        let version = &hello.product.version;
        hello.product.commit.as_ref().map_or_else(
            || format!("{name} {version}"),
            |commit| format!("{name} {version} ({commit})"),
        )
    }

    fn state_changed(&mut self, state: ProductState, address: Option<&str>) {
        if self.state == Some(state) {
            return;
        }
        self.state = Some(state);
        self.print_state(state, address);
    }

    fn print_state(&self, state: ProductState, address: Option<&str>) {
        match (state, address) {
            (ProductState::Ready | ProductState::Serving, Some(address)) => {
                self.routine(format!("yckr: {} ready at {address}", self.label));
            }
            (ProductState::Failed, _) => self.failure(format!("yckr: {} failed", self.product)),
            _ => self.routine(format!(
                "yckr: {} {}",
                self.product,
                Self::state_word(state)
            )),
        }
    }

    fn link_changed(&mut self, status: &ProductStatus) {
        if status.linked.is_none() || self.linked == status.linked {
            return;
        }
        self.linked = status.linked;
        self.print_link(status);
    }

    fn print_link(&self, status: &ProductStatus) {
        let version = status.peer_version.as_deref().unwrap_or("?");
        let address = status.peer_address.as_deref().unwrap_or("?");
        match status.linked {
            Some(true) => self.routine(format!(
                "yckr: {} linked to kyckr {version} at {address}",
                self.product
            )),
            _ => self.failure(format!("yckr: {} lost its backend", self.product)),
        }
    }

    fn report_silence(&mut self) {
        if self.silent {
            return;
        }
        self.silent = true;
        self.failure(format!("yckr: {} is not answering status", self.product));
    }

    fn answering_again(&mut self) {
        if !self.silent {
            return;
        }
        self.silent = false;
        self.failure(format!("yckr: {} answers status again", self.product));
    }

    fn state_word(state: ProductState) -> &'static str {
        match state {
            ProductState::Starting => "starting",
            ProductState::Ready => "ready",
            ProductState::Serving => "serving",
            ProductState::Restarting => "restarting",
            ProductState::Stopping => "stopping",
            ProductState::Failed => "failed",
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn seconds(delay: Duration) -> f64 {
        delay.as_millis() as f64 / Self::MILLISECONDS_PER_SECOND
    }
}
