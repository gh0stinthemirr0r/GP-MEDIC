use crate::services::connection_monitor::ConnectionMonitor;
use crate::services::db::Database;
use crate::services::event_bus::EventBus;
use crate::services::health_scorer::{HealthScore, HealthScorer};
use parking_lot::RwLock;
use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
pub struct MonitorAlert {
    pub metric: String,
    pub message: String,
    pub severity: String,
    pub value: f64,
    pub threshold: f64,
    pub timestamp: String,
}

pub struct BackgroundMonitor {
    event_bus: EventBus,
    db: Arc<Database>,
    connection_monitor: Arc<ConnectionMonitor>,
    current_health: RwLock<Option<HealthScore>>,
}

impl BackgroundMonitor {
    pub fn new(
        event_bus: EventBus,
        db: Arc<Database>,
        connection_monitor: Arc<ConnectionMonitor>,
    ) -> Self {
        Self {
            event_bus,
            db,
            connection_monitor,
            current_health: RwLock::new(None),
        }
    }

    /// Passive by default. No ping, DNS query, or third-party endpoint.
    pub async fn start(&self) {
        let mut samples = self.connection_monitor.samples();
        let cancel = self.connection_monitor.cancel_token();
        let mut scorer = HealthScorer::new();
        let mut last_alert = None;
        let mut next_write = Instant::now();
        let mut next_prune = Instant::now();
        loop {
            let state = samples.borrow_and_update().clone();
            let now = Instant::now();
            let health = scorer.observe(now, state);
            let previous =
                std::mem::replace(&mut *self.current_health.write(), health.clone()).is_some();
            if health.is_some() || previous {
                self.event_bus.emit("gp://health-score", &health);
            }
            if now >= next_write {
                if let Some(measurement) = health.as_ref() {
                    if let Err(error) = self
                        .db
                        .store_metric("tunnel_availability_pct", measurement.overall)
                        .await
                    {
                        tracing::warn!(%error, "Could not store VPN health measurement");
                    }
                    next_write = now + Duration::from_secs(30);
                    let threshold = match measurement.overall {
                        score if score < 50.0 => Some((50, "critical")),
                        score if score < 70.0 => Some((70, "warning")),
                        _ => None,
                    };
                    if threshold != last_alert {
                        if let Some((limit, severity)) = threshold {
                            self.event_bus.emit(
                                "gp://alert",
                                &MonitorAlert {
                                    metric: "tunnel_availability_pct".into(),
                                    message: format!(
                                        "Tunnel active in {:.0}% of observed samples",
                                        measurement.overall
                                    ),
                                    severity: severity.into(),
                                    value: measurement.overall,
                                    threshold: f64::from(limit),
                                    timestamp: measurement.timestamp.to_rfc3339(),
                                },
                            );
                        }
                        last_alert = threshold;
                    }
                } else {
                    last_alert = None;
                }
            }
            if now >= next_prune {
                let cutoff = chrono::Utc::now() - chrono::TimeDelta::days(30);
                if let Err(error) = self.db.prune_metrics(cutoff).await {
                    tracing::warn!(%error, "Could not prune old metrics");
                }
                next_prune = now + Duration::from_secs(3600);
            }
            tokio::select! {
                result = samples.changed() => if result.is_err() { break; },
                _ = cancel.cancelled() => break,
            }
        }
    }

    pub fn current_health(&self) -> Option<HealthScore> {
        self.current_health.read().clone()
    }
}
