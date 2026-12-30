use crate::models::connection::ConnectionState;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Composite health score with weighted components
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthScore {
    pub overall: f64,
    pub grade: HealthGrade,
    pub components: HealthComponents,
    pub timestamp: DateTime<Utc>,
    pub trend: HealthTrend,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum HealthGrade {
    Excellent,
    Good,
    Fair,
    Poor,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum HealthTrend {
    Improving,
    Stable,
    Degrading,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthComponents {
    pub uptime: ComponentScore,
    pub latency_stability: ComponentScore,
    pub keepalive_rate: ComponentScore,
    pub route_consistency: ComponentScore,
    pub dns_reliability: ComponentScore,
    pub reconnect_frequency: ComponentScore,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentScore {
    pub name: String,
    pub score: f64,
    pub weight: f64,
    pub status: String,
    pub detail: String,
}

impl ComponentScore {
    fn unmeasured(name: &str) -> Self {
        Self {
            name: name.into(),
            score: 0.0,
            weight: 0.0,
            status: "unmeasured".into(),
            detail: "No passive measurement available".into(),
        }
    }
}

const WINDOW: Duration = Duration::from_secs(15 * 60);

const W_UPTIME: f64 = 0.25;
const W_LATENCY: f64 = 0.20;
const W_KEEPALIVE: f64 = 0.20;
const W_ROUTES: f64 = 0.10;
const W_DNS: f64 = 0.15;
const W_RECONNECT: f64 = 0.10;

#[derive(Default)]
pub struct HealthScorer {
    history: Vec<f64>,
    samples: VecDeque<(Instant, bool)>,
}

impl HealthScorer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Only valid tunnel observations count. An on-demand client can spend
    /// hours disconnected by design, so start at the first confirmed tunnel.
    /// Keep passive measurements separate from the explicit benchmark model.
    pub fn observe(&mut self, now: Instant, state: ConnectionState) -> Option<HealthScore> {
        while self
            .samples
            .front()
            .is_some_and(|(t, _)| now.saturating_duration_since(*t) > WINDOW)
        {
            self.samples.pop_front();
        }
        if state == ConnectionState::NotInstalled {
            self.samples.clear();
        }
        if self.samples.is_empty() {
            self.history.clear();
            if state != ConnectionState::Connected {
                return None;
            }
        }
        let connected = match state {
            ConnectionState::Connected => true,
            ConnectionState::Disconnected | ConnectionState::Reconnecting => false,
            _ => return None,
        };
        self.samples.push_back((now, connected));
        let count = self.samples.len();
        let active = self.samples.iter().filter(|(_, up)| *up).count();
        let ratio = active as f64 / count as f64 * 100.0;
        let reconnects = self
            .samples
            .iter()
            .zip(self.samples.iter().skip(1))
            .filter(|((_, prev), (_, curr))| !*prev && *curr)
            .count();
        let continuity = if count > 1 {
            let stable = (count - 1 - reconnects) as f64 / (count - 1) as f64 * 100.0;
            ComponentScore {
                name: "Polls without a reconnect".into(),
                score: stable,
                weight: 0.0,
                status: classify(stable),
                detail: format!("{reconnects} recoveries across {} intervals", count - 1),
            }
        } else {
            ComponentScore::unmeasured("Polls without a reconnect")
        };
        let components = HealthComponents {
            uptime: ComponentScore {
                name: "Tunnel availability".into(),
                score: ratio,
                weight: 1.0,
                status: classify(ratio),
                detail: format!("{active} of {count} known samples connected in the last 15 min"),
            },
            latency_stability: ComponentScore::unmeasured("Latency stability"),
            keepalive_rate: ComponentScore::unmeasured("Keepalive success"),
            route_consistency: ComponentScore::unmeasured("Route consistency"),
            dns_reliability: ComponentScore::unmeasured("DNS reliability"),
            reconnect_frequency: continuity,
        };
        Some(self.summarize(ratio, components))
    }

    /// Score an explicit diagnostic benchmark with all seven measurements.
    #[allow(clippy::too_many_arguments)]
    pub fn compute(
        &mut self,
        uptime_ratio: f64,
        avg_latency_ms: f64,
        latency_jitter_ms: f64,
        keepalive_success_rate: f64,
        route_changes: u32,
        dns_failure_rate: f64,
        reconnects_per_hour: f64,
    ) -> HealthScore {
        let uptime = ComponentScore {
            name: "Connection Uptime".into(),
            score: (uptime_ratio * 100.0).min(100.0),
            weight: W_UPTIME,
            status: classify(uptime_ratio * 100.0),
            detail: format!("{:.1}% uptime", uptime_ratio * 100.0),
        };

        let latency_score = score_latency(avg_latency_ms, latency_jitter_ms);
        let latency = ComponentScore {
            name: "Latency Stability".into(),
            score: latency_score,
            weight: W_LATENCY,
            status: classify(latency_score),
            detail: format!(
                "{:.0}ms avg, {:.1}ms jitter",
                avg_latency_ms, latency_jitter_ms
            ),
        };

        let keepalive = ComponentScore {
            name: "Keepalive Success".into(),
            score: (keepalive_success_rate * 100.0).min(100.0),
            weight: W_KEEPALIVE,
            status: classify(keepalive_success_rate * 100.0),
            detail: format!("{:.1}% success rate", keepalive_success_rate * 100.0),
        };

        let route_score = score_route_changes(route_changes);
        let routes = ComponentScore {
            name: "Route Consistency".into(),
            score: route_score,
            weight: W_ROUTES,
            status: classify(route_score),
            detail: format!("{} unexpected changes", route_changes),
        };

        let dns_score = ((1.0 - dns_failure_rate) * 100.0).max(0.0);
        let dns = ComponentScore {
            name: "DNS Reliability".into(),
            score: dns_score,
            weight: W_DNS,
            status: classify(dns_score),
            detail: format!("{:.1}% failure rate", dns_failure_rate * 100.0),
        };

        let reconnect_score = score_reconnects(reconnects_per_hour);
        let reconnect = ComponentScore {
            name: "Reconnection Frequency".into(),
            score: reconnect_score,
            weight: W_RECONNECT,
            status: classify(reconnect_score),
            detail: format!("{:.1}/hr", reconnects_per_hour),
        };

        let overall = uptime.score * uptime.weight
            + latency.score * latency.weight
            + keepalive.score * keepalive.weight
            + routes.score * routes.weight
            + dns.score * dns.weight
            + reconnect.score * reconnect.weight;

        self.summarize(
            overall,
            HealthComponents {
                uptime,
                latency_stability: latency,
                keepalive_rate: keepalive,
                route_consistency: routes,
                dns_reliability: dns,
                reconnect_frequency: reconnect,
            },
        )
    }

    fn summarize(&mut self, overall: f64, components: HealthComponents) -> HealthScore {
        let clamped = overall.clamp(0.0, 100.0);
        let grade = match clamped as u32 {
            90..=100 => HealthGrade::Excellent,
            70..=89 => HealthGrade::Good,
            50..=69 => HealthGrade::Fair,
            25..=49 => HealthGrade::Poor,
            _ => HealthGrade::Critical,
        };

        self.history.push(clamped);
        if self.history.len() > 20 {
            self.history.remove(0);
        }

        let trend = if self.history.len() >= 5 {
            let recent_avg: f64 = self.history[self.history.len() - 3..].iter().sum::<f64>() / 3.0;
            let older_len = 3.min(self.history.len() - 3);
            let older_avg: f64 = self.history[..older_len].iter().sum::<f64>() / older_len as f64;
            if recent_avg > older_avg + 5.0 {
                HealthTrend::Improving
            } else if recent_avg < older_avg - 5.0 {
                HealthTrend::Degrading
            } else {
                HealthTrend::Stable
            }
        } else {
            HealthTrend::Stable
        };

        HealthScore {
            overall: clamped,
            grade,
            components,
            timestamp: Utc::now(),
            trend,
        }
    }
}

fn classify(score: f64) -> String {
    match score.clamp(0.0, 100.0) as u32 {
        70..=100 => "healthy".into(),
        40..=69 => "degraded".into(),
        _ => "critical".into(),
    }
}

fn score_latency(avg_ms: f64, jitter_ms: f64) -> f64 {
    let avg_score = if avg_ms < 50.0 {
        100.0
    } else if avg_ms < 100.0 {
        80.0
    } else if avg_ms < 200.0 {
        60.0
    } else {
        (40.0 - (avg_ms - 200.0) / 10.0).max(0.0)
    };

    let jitter_score = if jitter_ms < 10.0 {
        100.0
    } else if jitter_ms < 20.0 {
        80.0
    } else if jitter_ms < 50.0 {
        60.0
    } else {
        (40.0 - (jitter_ms - 50.0) / 5.0).max(0.0)
    };

    (avg_score * 0.6 + jitter_score * 0.4).min(100.0)
}

fn score_route_changes(changes: u32) -> f64 {
    match changes {
        0 => 100.0,
        1 => 90.0,
        2..=3 => 70.0,
        4..=5 => 50.0,
        _ => (30.0 - (changes as f64 - 5.0) * 5.0).max(0.0),
    }
}

fn score_reconnects(per_hour: f64) -> f64 {
    if per_hour < 0.1 {
        100.0
    } else if per_hour < 0.5 {
        85.0
    } else if per_hour < 1.0 {
        70.0
    } else if per_hour < 3.0 {
        40.0
    } else {
        (20.0 - per_hour * 2.0).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_samples_never_invent_measurements() {
        use ConnectionState::*;
        let mut scorer = HealthScorer::new();
        let t = Instant::now();
        for state in [Unknown, Disconnected, ServiceOnly, NotInstalled] {
            assert!(scorer.observe(t, state).is_none());
        }
        let start = scorer.observe(t, Connected).unwrap();
        assert_eq!(start.overall, 100.);
        assert_eq!(start.components.dns_reliability.status, "unmeasured");
        assert_eq!(start.components.latency_stability.weight, 0.);
        assert!(scorer.observe(t, Unknown).is_none());
        assert_eq!(scorer.observe(t, Disconnected).unwrap().overall, 50.);
        let resumed = scorer.observe(t, Connected).unwrap();
        assert!(resumed
            .components
            .reconnect_frequency
            .detail
            .starts_with("1 "));
        assert!(scorer
            .observe(t + WINDOW + Duration::from_secs(1), Disconnected)
            .is_none());
    }

    #[test]
    fn test_health_score_excellent() {
        let mut scorer = HealthScorer::new();
        let score = scorer.compute(0.99, 30.0, 5.0, 0.99, 0, 0.01, 0.05);
        assert!(score.overall >= 90.0);
        assert_eq!(score.grade, HealthGrade::Excellent);
    }

    #[test]
    fn test_health_score_poor() {
        let mut scorer = HealthScorer::new();
        let score = scorer.compute(0.5, 300.0, 80.0, 0.5, 10, 0.4, 5.0);
        assert!(score.overall < 50.0);
    }

    #[test]
    fn test_trend_detection() {
        let mut scorer = HealthScorer::new();
        // Push low scores first
        for _ in 0..5 {
            scorer.compute(0.5, 300.0, 80.0, 0.5, 10, 0.4, 5.0);
        }
        // Then high scores
        for _ in 0..5 {
            let score = scorer.compute(0.99, 30.0, 5.0, 0.99, 0, 0.01, 0.05);
            if scorer.history.len() >= 5 {
                assert_eq!(score.trend, HealthTrend::Improving);
            }
        }
    }

    #[test]
    fn test_classify_thresholds() {
        assert_eq!(classify(85.0), "healthy");
        assert_eq!(classify(55.0), "degraded");
        assert_eq!(classify(20.0), "critical");
    }

    #[test]
    fn test_score_latency() {
        assert_eq!(score_latency(30.0, 5.0), 100.0);
        assert!(score_latency(150.0, 30.0) > 40.0);
        assert!(score_latency(500.0, 100.0) < 20.0);
    }
}
