use super::control_source::ControlSource;
use tokio::sync::watch;
use yckr_contracts::{
    LauncherLine, ProductEvent, ProductIdentity, ProductName, ProductState, ProductStatus,
};

pub(crate) struct TestSource {
    changes: watch::Sender<ProductState>,
}

impl TestSource {
    const VERSION: &'static str = "1.0.0";

    pub(crate) fn new() -> Self {
        Self {
            changes: watch::channel(ProductState::Ready).0,
        }
    }
}

impl ControlSource for TestSource {
    type View = ProductState;

    fn identity(&self) -> ProductIdentity {
        ProductIdentity {
            name: ProductName::Kyckr,
            version: String::from(Self::VERSION),
            commit: None,
        }
    }

    fn status(&self) -> ProductStatus {
        ProductStatus {
            product: ProductName::Kyckr,
            version: String::from(Self::VERSION),
            state: ProductState::Ready,
            since_ms: 0,
            address: None,
            linked: None,
            peer_version: None,
            peer_address: None,
        }
    }

    fn changes(&self) -> watch::Receiver<ProductState> {
        self.changes.subscribe()
    }

    fn event(&self, view: &ProductState) -> ProductEvent {
        ProductEvent {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            state: *view,
            address: None,
            detail: None,
        }
    }
}
