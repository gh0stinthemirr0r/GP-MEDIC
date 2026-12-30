use crate::gp::state::GpStateEngine;
use crate::models::connection::ConnectionState;
use crate::services::event_bus::EventBus;
use crate::services::session_recorder::SessionRecorder;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

/// One passive snapshot feeds both the UI and the health service.
const DEFAULT_POLL_INTERVAL: Duration = Duration::from_secs(2);

pub struct ConnectionMonitor {
    state_engine: GpStateEngine,
    event_bus: EventBus,
    session_recorder: Arc<SessionRecorder>,
    samples: watch::Sender<ConnectionState>,
    poll_interval: Duration,
    cancel_token: CancellationToken,
}

impl ConnectionMonitor {
    pub fn new(event_bus: EventBus, session_recorder: Arc<SessionRecorder>) -> Self {
        Self {
            state_engine: GpStateEngine::new(),
            event_bus,
            session_recorder,
            samples: watch::channel(ConnectionState::Unknown).0,
            poll_interval: DEFAULT_POLL_INTERVAL,
            cancel_token: CancellationToken::new(),
        }
    }

    pub async fn start(&self) {
        tracing::info!(
            interval_ms = self.poll_interval.as_millis() as u64,
            "Connection monitor started"
        );

        let mut interval = tokio::time::interval(self.poll_interval);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    self.execute_poll_cycle().await;
                }
                _ = self.cancel_token.cancelled() => {
                    tracing::info!("Connection monitor stopped");
                    break;
                }
            }
        }
    }

    async fn execute_poll_cycle(&self) {
        let change = self.state_engine.poll().await;
        self.samples.send_replace(self.state_engine.state());
        if let Some(change) = change {
            self.event_bus.emit_connection_state(&change);
            self.session_recorder.record_state_change(&change).await;
        }
    }

    pub fn samples(&self) -> watch::Receiver<ConnectionState> {
        self.samples.subscribe()
    }

    pub fn current_state(&self) -> crate::models::connection::GpConnectionInfo {
        self.state_engine.current()
    }

    pub fn cancel_token(&self) -> CancellationToken {
        self.cancel_token.clone()
    }

    pub fn stop(&self) {
        self.cancel_token.cancel();
    }
}
