//! Fleet Conservation Tracker
//!
//! Scores an agent session: γ + η = C
//!
//! Where:
//! - γ (gamma) = generation/computation cost score (tokens, time, tool calls)
//! - η (eta) = innovation/novelty value (unique operations, code changes, discoveries)
//! - C = their sum. The two scores are independent: nothing forces C to be 1.
//!
//! The status compares γ with η; drift says how far C is from 1.

mod budget;
mod eta;
mod gamma;
mod report;

pub use budget::{BudgetConfig, DriftStatus};
pub use eta::{InnovationEvent, InnovationTracker};
pub use gamma::{GenerationEvent, GenerationTracker};
pub use report::{ConservationReport, ReportFormatter};

use std::collections::HashMap;

/// The conservation tracker — the main entry point.
///
/// Accumulates generation costs and innovation values, then reports
/// whether the agent is operating within its conservation budget.
#[derive(Debug, Clone)]
pub struct ConservationTracker {
    config: BudgetConfig,
    gamma: GenerationTracker,
    eta: InnovationTracker,
    session_start: chrono::DateTime<chrono::Utc>,
    /// Named checkpoints for multi-phase tracking
    checkpoints: HashMap<String, ConservationReport>,
}

impl ConservationTracker {
    /// Create a new tracker with the given budget configuration.
    pub fn new(config: BudgetConfig) -> Self {
        Self {
            config,
            gamma: GenerationTracker::new(),
            eta: InnovationTracker::new(),
            session_start: chrono::Utc::now(),
            checkpoints: HashMap::new(),
        }
    }

    /// Record a generation (computation) event.
    pub fn record_generation(&mut self, event: GenerationEvent) {
        self.gamma.record(event);
    }

    /// Record an innovation (novel output) event.
    pub fn record_innovation(&mut self, event: InnovationEvent) {
        self.eta.record(event);
    }

    /// Generate a conservation report for the current session.
    pub fn report(&self) -> ConservationReport {
        let mut gamma = self.gamma.normalized_cost(&self.config);
        let mut eta = self.eta.normalized_value(&self.config);
        let status = self.config.classify(gamma, eta);
        if !gamma.is_finite() || !eta.is_finite() {
            (gamma, eta) = (0.0, 0.0);
        }
        let conservation = gamma + eta;
        let drift = (conservation - 1.0).abs();

        ConservationReport {
            gamma,
            eta,
            drift_tolerance: self.config.drift_tolerance,
            conservation,
            drift,
            status,
            total_tokens: self.gamma.total_tokens(),
            total_api_calls: self.gamma.total_api_calls(),
            total_duration_ms: self.gamma.total_duration_ms(),
            total_tool_calls: self.gamma.total_tool_calls(),
            files_changed: self.eta.total_files_changed(),
            lines_added: self.eta.total_lines_added(),
            lines_removed: self.eta.total_lines_removed(),
            tests_passed: self.eta.total_tests_passed(),
            unique_operations: self.eta.unique_operation_count(),
            session_duration: chrono::Utc::now() - self.session_start,
        }
    }

    /// Save a named checkpoint of the current state.
    pub fn checkpoint(&mut self, name: impl Into<String>) {
        let name = name.into();
        self.checkpoints.insert(name, self.report());
    }

    /// Retrieve a saved checkpoint.
    pub fn get_checkpoint(&self, name: &str) -> Option<&ConservationReport> {
        self.checkpoints.get(name)
    }

    /// Reset all accumulated state, keeping the same config.
    pub fn reset(&mut self) {
        self.gamma = GenerationTracker::new();
        self.eta = InnovationTracker::new();
        self.session_start = chrono::Utc::now();
        self.checkpoints.clear();
    }

    /// Get the budget configuration.
    pub fn config(&self) -> &BudgetConfig {
        &self.config
    }

    /// Update the budget configuration.
    pub fn set_config(&mut self, config: BudgetConfig) {
        self.config = config;
    }
}

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_conservation() {
        let mut tracker = ConservationTracker::new(BudgetConfig::default());

        tracker.record_generation(GenerationEvent {
            tokens_used: 1500,
            duration_ms: 2300,
            tool_calls: 3,
        });

        tracker.record_innovation(InnovationEvent {
            files_changed: 2,
            lines_added: 45,
            lines_removed: 12,
            tests_passed: 4,
            operation_type: None,
        });

        let report = tracker.report();
        assert!(report.gamma > 0.0);
        assert!(report.eta > 0.0);
        assert!(report.conservation > 0.0);
    }

    #[test]
    fn test_generation_heavy_drift() {
        let mut tracker = ConservationTracker::new(BudgetConfig::default());

        // Lots of generation, no innovation
        for _ in 0..10 {
            tracker.record_generation(GenerationEvent {
                tokens_used: 2000,
                duration_ms: 5000,
                tool_calls: 5,
            });
        }

        let report = tracker.report();
        assert!(matches!(report.status, DriftStatus::GenerationHeavy));
    }

    #[test]
    fn test_checkpoints() {
        let mut tracker = ConservationTracker::new(BudgetConfig::default());

        tracker.record_generation(GenerationEvent {
            tokens_used: 500,
            duration_ms: 100,
            tool_calls: 1,
        });
        tracker.checkpoint("phase1");

        tracker.record_innovation(InnovationEvent {
            files_changed: 1,
            lines_added: 10,
            lines_removed: 0,
            tests_passed: 1,
            operation_type: None,
        });
        tracker.checkpoint("phase2");

        let phase1 = tracker.get_checkpoint("phase1").unwrap();
        let phase2 = tracker.get_checkpoint("phase2").unwrap();

        // Phase2 should have higher eta
        assert!(phase2.eta > phase1.eta);
    }

    #[test]
    fn test_reset() {
        let mut tracker = ConservationTracker::new(BudgetConfig::default());

        tracker.record_generation(GenerationEvent {
            tokens_used: 5000,
            duration_ms: 10000,
            tool_calls: 10,
        });

        let before = tracker.report();
        assert!(before.total_tokens > 0);

        tracker.reset();
        let after = tracker.report();
        assert_eq!(after.total_tokens, 0);
        assert_eq!(after.total_api_calls, 0);
    }
}
