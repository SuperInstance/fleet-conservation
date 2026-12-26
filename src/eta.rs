//! Innovation value tracking (η)
//!
//! Tracks the novel value produced by agent operations:
//! - Files changed
//! - Lines of code added/removed
//! - Tests passing
//! - Unique operation types

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A single innovation event — one unit of novel output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InnovationEvent {
    /// Number of files modified or created.
    pub files_changed: u32,
    /// Lines of code added.
    pub lines_added: u32,
    /// Lines of code removed (cleanup/refactor counts!).
    pub lines_removed: u32,
    /// Number of tests that passed as a result.
    pub tests_passed: u32,
    /// Optional operation type label for uniqueness tracking.
    pub operation_type: Option<String>,
}

/// Accumulates innovation value over time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InnovationTracker {
    total_files_changed: u32,
    total_lines_added: u32,
    total_lines_removed: u32,
    total_tests_passed: u32,
    event_count: u64,
    unique_operations: HashSet<String>,
}

impl InnovationTracker {
    pub fn new() -> Self {
        Self {
            total_files_changed: 0,
            total_lines_added: 0,
            total_lines_removed: 0,
            total_tests_passed: 0,
            event_count: 0,
            unique_operations: HashSet::new(),
        }
    }

    /// Record an innovation event.
    pub fn record(&mut self, event: InnovationEvent) {
        self.total_files_changed = self.total_files_changed.saturating_add(event.files_changed);
        self.total_lines_added = self.total_lines_added.saturating_add(event.lines_added);
        self.total_lines_removed = self.total_lines_removed.saturating_add(event.lines_removed);
        self.total_tests_passed = self.total_tests_passed.saturating_add(event.tests_passed);
        self.event_count = self.event_count.saturating_add(1);

        if let Some(op) = &event.operation_type {
            self.unique_operations.insert(op.clone());
        }
    }

    /// Total files changed across all events.
    pub fn total_files_changed(&self) -> u32 {
        self.total_files_changed
    }

    /// Total lines added.
    pub fn total_lines_added(&self) -> u32 {
        self.total_lines_added
    }

    /// Total lines removed.
    pub fn total_lines_removed(&self) -> u32 {
        self.total_lines_removed
    }

    /// Total tests passed.
    pub fn total_tests_passed(&self) -> u32 {
        self.total_tests_passed
    }

    /// Number of unique operation types seen.
    pub fn unique_operation_count(&self) -> usize {
        self.unique_operations.len()
    }

    /// Total number of innovation events.
    pub fn event_count(&self) -> u64 {
        self.event_count
    }

    /// Compute normalized η value in [0, 1] relative to the budget config.
    ///
    /// Innovation value is a weighted sum of:
    /// - Code change density (lines changed / line budget)
    /// - Test pass rate (tests / test budget)
    /// - Operation diversity (unique ops / diversity budget)
    ///
    /// We also give a bonus for removals (cleanup is valuable!).
    pub fn normalized_value(&self, config: &crate::BudgetConfig) -> f64 {
        let weights = [
            config.line_weight,
            config.test_weight,
            config.diversity_weight,
        ];
        if !weights.iter().all(|w| w.is_finite() && *w >= 0.0) {
            return f64::NAN;
        }
        let total_lines = u64::from(self.total_lines_added) + u64::from(self.total_lines_removed);
        let line_ratio = if config.line_budget > 0 {
            (total_lines as f64 / config.line_budget as f64).min(1.0)
        } else {
            0.0
        };

        let test_ratio = if config.test_budget > 0 {
            (self.total_tests_passed as f64 / config.test_budget as f64).min(1.0)
        } else {
            0.0
        };

        let diversity_ratio = if config.diversity_budget > 0 {
            (self.unique_operations.len() as f64 / config.diversity_budget as f64).min(1.0)
        } else {
            0.0
        };

        // Weighted combination
        let eta = (line_ratio * config.line_weight)
            + (test_ratio * config.test_weight)
            + (diversity_ratio * config.diversity_weight);

        eta.min(1.0)
    }
}

impl Default for InnovationTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BudgetConfig;

    #[test]
    fn test_empty_tracker() {
        let tracker = InnovationTracker::new();
        assert_eq!(tracker.total_files_changed(), 0);
        assert_eq!(tracker.total_lines_added(), 0);
        assert_eq!(tracker.total_lines_removed(), 0);
        assert_eq!(tracker.total_tests_passed(), 0);
        assert_eq!(tracker.unique_operation_count(), 0);
    }

    #[test]
    fn test_record_event() {
        let mut tracker = InnovationTracker::new();
        tracker.record(InnovationEvent {
            files_changed: 3,
            lines_added: 100,
            lines_removed: 20,
            tests_passed: 5,
            operation_type: Some("refactor".into()),
        });
        assert_eq!(tracker.total_files_changed(), 3);
        assert_eq!(tracker.total_lines_added(), 100);
        assert_eq!(tracker.total_lines_removed(), 20);
        assert_eq!(tracker.total_tests_passed(), 5);
        assert_eq!(tracker.unique_operation_count(), 1);
    }

    #[test]
    fn test_unique_operations() {
        let mut tracker = InnovationTracker::new();
        tracker.record(InnovationEvent {
            files_changed: 1,
            lines_added: 10,
            lines_removed: 0,
            tests_passed: 0,
            operation_type: Some("create".into()),
        });
        tracker.record(InnovationEvent {
            files_changed: 1,
            lines_added: 10,
            lines_removed: 0,
            tests_passed: 0,
            operation_type: Some("create".into()),
        });
        tracker.record(InnovationEvent {
            files_changed: 1,
            lines_added: 5,
            lines_removed: 5,
            tests_passed: 1,
            operation_type: Some("refactor".into()),
        });
        assert_eq!(tracker.unique_operation_count(), 2);
    }

    #[test]
    fn test_normalized_value_empty() {
        let tracker = InnovationTracker::new();
        let config = BudgetConfig::default();
        assert_eq!(tracker.normalized_value(&config), 0.0);
    }

    #[test]
    fn test_normalized_value_partial() {
        let mut tracker = InnovationTracker::new();
        tracker.record(InnovationEvent {
            files_changed: 5,
            lines_added: 200,
            lines_removed: 50,
            tests_passed: 10,
            operation_type: Some("implement".into()),
        });
        let config = BudgetConfig::default();
        let value = tracker.normalized_value(&config);
        assert!(value > 0.0 && value < 1.0);
    }
}
