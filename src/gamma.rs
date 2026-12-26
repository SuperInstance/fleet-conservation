//! Generation cost tracking (γ)
//!
//! Tracks the computational cost of agent operations:
//! - Token usage
//! - API call count
//! - Wall-clock time
//! - Tool call count

use serde::{Deserialize, Serialize};

/// A single generation event — one unit of computation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationEvent {
    /// Number of tokens consumed by this generation.
    pub tokens_used: u64,
    /// Wall-clock time in milliseconds.
    pub duration_ms: u64,
    /// Number of tool calls made during this generation.
    pub tool_calls: u32,
}

/// Accumulates generation cost over time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationTracker {
    total_tokens_used: u64,
    total_duration_ms: u64,
    total_tool_calls: u32,
    event_count: u64,
}

impl GenerationTracker {
    pub fn new() -> Self {
        Self {
            total_tokens_used: 0,
            total_duration_ms: 0,
            total_tool_calls: 0,
            event_count: 0,
        }
    }

    /// Record a generation event.
    pub fn record(&mut self, event: GenerationEvent) {
        self.total_tokens_used = self.total_tokens_used.saturating_add(event.tokens_used);
        self.total_duration_ms = self.total_duration_ms.saturating_add(event.duration_ms);
        self.total_tool_calls = self.total_tool_calls.saturating_add(event.tool_calls);
        self.event_count = self.event_count.saturating_add(1);
    }

    /// Total tokens used across all events.
    pub fn total_tokens(&self) -> u64 {
        self.total_tokens_used
    }

    /// Total number of API calls (events).
    pub fn total_api_calls(&self) -> u64 {
        self.event_count
    }

    /// Total wall-clock duration in milliseconds.
    pub fn total_duration_ms(&self) -> u64 {
        self.total_duration_ms
    }

    /// Total number of tool calls.
    pub fn total_tool_calls(&self) -> u32 {
        self.total_tool_calls
    }

    /// Compute normalized γ cost in [0, 1] relative to the budget config.
    ///
    /// The cost is a weighted sum of:
    /// - Token usage ratio (tokens / token budget)
    /// - Duration ratio (duration / duration budget)
    /// - Tool call density (tool_calls / call budget)
    ///
    /// Each component is capped at 1.0, then weighted and summed. A budget of 0
    /// switches its component off. NaN if a weight is negative or not finite.
    pub fn normalized_cost(&self, config: &crate::BudgetConfig) -> f64 {
        let weights = [
            config.token_weight,
            config.duration_weight,
            config.call_weight,
        ];
        if !weights.iter().all(|w| w.is_finite() && *w >= 0.0) {
            return f64::NAN;
        }

        let token_ratio = if config.token_budget > 0 {
            (self.total_tokens_used as f64 / config.token_budget as f64).min(1.0)
        } else {
            0.0
        };

        let duration_ratio = if config.duration_budget_ms > 0 {
            (self.total_duration_ms as f64 / config.duration_budget_ms as f64).min(1.0)
        } else {
            0.0
        };

        let call_ratio = if config.call_budget > 0 {
            (self.total_tool_calls as f64 / config.call_budget as f64).min(1.0)
        } else {
            0.0
        };

        // Weighted combination: tokens matter most, then time, then tool calls
        let gamma = (token_ratio * config.token_weight)
            + (duration_ratio * config.duration_weight)
            + (call_ratio * config.call_weight);

        gamma.min(1.0)
    }
}

impl Default for GenerationTracker {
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
        let tracker = GenerationTracker::new();
        assert_eq!(tracker.total_tokens(), 0);
        assert_eq!(tracker.total_api_calls(), 0);
        assert_eq!(tracker.total_duration_ms(), 0);
        assert_eq!(tracker.total_tool_calls(), 0);
    }

    #[test]
    fn test_record_event() {
        let mut tracker = GenerationTracker::new();
        tracker.record(GenerationEvent {
            tokens_used: 100,
            duration_ms: 500,
            tool_calls: 2,
        });
        assert_eq!(tracker.total_tokens(), 100);
        assert_eq!(tracker.total_api_calls(), 1);
        assert_eq!(tracker.total_duration_ms(), 500);
        assert_eq!(tracker.total_tool_calls(), 2);
    }

    #[test]
    fn test_accumulation() {
        let mut tracker = GenerationTracker::new();
        tracker.record(GenerationEvent {
            tokens_used: 100,
            duration_ms: 200,
            tool_calls: 1,
        });
        tracker.record(GenerationEvent {
            tokens_used: 300,
            duration_ms: 400,
            tool_calls: 3,
        });
        assert_eq!(tracker.total_tokens(), 400);
        assert_eq!(tracker.total_api_calls(), 2);
        assert_eq!(tracker.total_duration_ms(), 600);
        assert_eq!(tracker.total_tool_calls(), 4);
    }

    #[test]
    fn test_normalized_cost_empty() {
        let tracker = GenerationTracker::new();
        let config = BudgetConfig::default();
        assert_eq!(tracker.normalized_cost(&config), 0.0);
    }

    #[test]
    fn test_normalized_cost_partial() {
        let mut tracker = GenerationTracker::new();
        tracker.record(GenerationEvent {
            tokens_used: 5000, // half of default 10000 budget
            duration_ms: 1000,
            tool_calls: 5,
        });
        let config = BudgetConfig::default();
        let cost = tracker.normalized_cost(&config);
        assert!(cost > 0.0 && cost < 1.0);
    }

    #[test]
    fn test_normalized_cost_capped() {
        let mut tracker = GenerationTracker::new();
        // Exceed all budgets
        for _ in 0..20 {
            tracker.record(GenerationEvent {
                tokens_used: 5000,
                duration_ms: 10000,
                tool_calls: 50,
            });
        }
        let config = BudgetConfig::default();
        let cost = tracker.normalized_cost(&config);
        assert_eq!(cost, 1.0);
    }
}
