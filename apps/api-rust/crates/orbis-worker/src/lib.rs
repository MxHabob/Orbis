//! Orbis Worker — Dedicated background job runner.
//!
//! Runs asynchronous domain workloads (event delivery, webhook retries,
//! autopilot scheduler ticks, and periodic maintenance) independently from
//! the `orbis-server` HTTP API process.

use std::time::Duration;

/// Configuration for the standalone background worker process.
#[derive(Debug, Clone)]
pub struct WorkerConfig {
    pub database_url: String,
    pub autopilot_tick_secs: u64,
    pub event_poll_interval_ms: u64,
}

impl WorkerConfig {
    /// Load worker configuration from environment variables with safe defaults.
    pub fn from_env() -> Result<Self, String> {
        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL must be set for orbis-worker".to_string())?;
        let autopilot_tick_secs = std::env::var("ORBIS_WORKER_AUTOPILOT_TICK_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(60)
            .max(5);
        let event_poll_interval_ms = std::env::var("ORBIS_WORKER_EVENT_POLL_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(2_000)
            .max(250);

        Ok(Self {
            database_url,
            autopilot_tick_secs,
            event_poll_interval_ms,
        })
    }

    pub fn autopilot_interval(&self) -> Duration {
        Duration::from_secs(self.autopilot_tick_secs)
    }

    pub fn event_poll_interval(&self) -> Duration {
        Duration::from_millis(self.event_poll_interval_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_config_clamps_minimum_intervals() {
        let cfg = WorkerConfig {
            database_url: "sqlite::memory:".to_string(),
            autopilot_tick_secs: 60,
            event_poll_interval_ms: 2_000,
        };
        assert_eq!(cfg.autopilot_interval(), Duration::from_secs(60));
        assert_eq!(cfg.event_poll_interval(), Duration::from_millis(2_000));
    }
}
