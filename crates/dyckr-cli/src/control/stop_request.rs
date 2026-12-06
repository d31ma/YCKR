use super::stop_reason::StopReason;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

pub struct StopRequest {
    sender: UnboundedSender<StopReason>,
    receiver: UnboundedReceiver<StopReason>,
}

impl StopRequest {
    #[must_use]
    pub fn new() -> Self {
        let (sender, receiver) = unbounded_channel();
        Self { sender, receiver }
    }

    #[must_use]
    pub fn sender(&self) -> UnboundedSender<StopReason> {
        self.sender.clone()
    }

    pub async fn asked(mut self) -> StopReason {
        let received = self.receiver.recv().await;
        Self::reason_or_wait(received).await
    }

    async fn reason_or_wait(received: Option<StopReason>) -> StopReason {
        let Some(reason) = received else {
            return std::future::pending().await;
        };
        reason
    }
}

impl Default for StopRequest {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::StopRequest;
    use crate::control::stop_reason::StopReason;
    use std::time::Duration;

    #[tokio::test]
    async fn the_first_reason_wins_so_a_later_end_of_input_keeps_the_shutdown() {
        let request = StopRequest::new();
        let sender = request.sender();
        let shutdown = StopReason::Shutdown(Duration::from_secs(2));
        sender.send(shutdown).unwrap_or_else(|_| unreachable!());
        sender
            .send(StopReason::InputEnded)
            .unwrap_or_else(|_| unreachable!());
        assert_eq!(request.asked().await, shutdown);
    }
}
