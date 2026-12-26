//! Budget computation and drift detection
//!
//! The conservation law states γ + η = C.
//! In normalized terms, γ + η should ≈ 1.0.
//! Drift from 1.0 indicates imbalance.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Status of the conservation budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriftStatus {
    /// γ + η ≈ 1.0: agent is operating efficiently.
    Balanced,
    /// γ >> η: too much computation, not enough output. Agent is spinning.
    GenerationHeavy,
    /// η >> γ: high innovation relative to computation. Unusually efficient.
    InnovationHeavy,
    /// Nothing was recorded, or the configuration cannot be used.
    Unknown,
}

impl fmt::Display for DriftStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DriftStatus::Balanced => write!(f, "✓ BALANCED"),
            DriftStatus::GenerationHeavy => write!(f, "⚠ GENERATION HEAVY"),
            DriftStatus::InnovationHeavy => write!(f, "⚡ INNOVATION HEAVY"),
            DriftStatus::Unknown => write!(f, "? NOT KNOWN"),
        }
    }
}

/// Configuration for the conservation budget.
///
/// Budgets define the "capacity" for each dimension. Normalized ratios
/// are computed against these budgets.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetConfig {
    // Generation budgets (γ components)
    /// Maximum tokens before γ is fully saturated.
    pub token_budget: u64,
    /// Weight of token usage in γ computation.
    pub token_weight: f64,
    /// Maximum duration in ms before duration component saturates.
    pub duration_budget_ms: u64,
    /// Weight of duration in γ computation.
    pub duration_weight: f64,
    /// Maximum tool calls before call component saturates.
    pub call_budget: u32,
    /// Weight of tool calls in γ computation.
    pub call_weight: f64,

    // Innovation budgets (η components)
    /// Maximum lines changed before η is fully saturated.
    pub line_budget: u32,
    /// Weight of line changes in η computation.
    pub line_weight: f64,
    /// Maximum tests passed before test component saturates.
    pub test_budget: u32,
    /// Weight of tests in η computation.
    pub test_weight: f64,
    /// Maximum unique operations before diversity component saturates.
    pub diversity_budget: usize,
    /// Weight of operation diversity in η computation.
    pub diversity_weight: f64,

    // Conservation thresholds
    /// How far from 1.0 before we flag drift.
    pub drift_tolerance: f64,
    /// Share of γ (or of η) in γ + η above which the session is called
    /// generation (or innovation) heavy. Must be in [0.5, 1].
    pub generation_warning_ratio: f64,
}

impl Default for BudgetConfig {
    fn default() -> Self {
        Self {
            // Generation budgets
            token_budget: 10_000,
            token_weight: 0.5,
            duration_budget_ms: 60_000, // 1 minute
            duration_weight: 0.3,
            call_budget: 100,
            call_weight: 0.2,

            // Innovation budgets
            line_budget: 500,
            line_weight: 0.4,
            test_budget: 50,
            test_weight: 0.3,
            diversity_budget: 20,
            diversity_weight: 0.3,

            // Conservation thresholds
            drift_tolerance: 0.15,
            generation_warning_ratio: 0.75,
        }
    }
}

impl BudgetConfig {
    /// Config suitable for short sessions (quick tasks).
    pub fn short_session() -> Self {
        Self {
            token_budget: 2_000,
            duration_budget_ms: 10_000,
            call_budget: 20,
            line_budget: 100,
            test_budget: 10,
            diversity_budget: 5,
            ..Self::default()
        }
    }

    /// Config suitable for long sessions (complex projects).
    pub fn long_session() -> Self {
        Self {
            token_budget: 100_000,
            duration_budget_ms: 600_000, // 10 minutes
            call_budget: 500,
            line_budget: 5_000,
            test_budget: 500,
            diversity_budget: 100,
            ..Self::default()
        }
    }

    /// Config for CI/CD pipelines.
    pub fn ci_pipeline() -> Self {
        Self {
            token_budget: 50_000,
            duration_budget_ms: 300_000,
            call_budget: 200,
            line_budget: 2_000,
            test_budget: 200,
            diversity_budget: 50,
            drift_tolerance: 0.20,
            ..Self::default()
        }
    }

    /// The status for two scores.
    pub fn classify(&self, gamma: f64, eta: f64) -> DriftStatus {
        let total = gamma + eta;
        let ratio = self.generation_warning_ratio;
        let usable = gamma >= 0.0 && eta >= 0.0 && total.is_finite() && total > 0.0;
        if !usable || !(0.5..=1.0).contains(&ratio) {
            DriftStatus::Unknown
        } else if gamma / total > ratio {
            DriftStatus::GenerationHeavy
        } else if eta / total > ratio {
            DriftStatus::InnovationHeavy
        } else {
            DriftStatus::Balanced
        }
    }

    /// Check if the drift is within acceptable bounds.
    pub fn is_drift_acceptable(&self, drift: f64) -> bool {
        drift <= self.drift_tolerance
    }

    /// Check if the agent is spending too much on generation.
    pub fn is_generation_heavy(&self, gamma: f64, eta: f64) -> bool {
        let ratio = if (gamma + eta) > 0.0 {
            gamma / (gamma + eta)
        } else {
            0.0
        };
        ratio > self.generation_warning_ratio
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = BudgetConfig::default();
        assert_eq!(config.token_budget, 10_000);
        assert_eq!(config.line_budget, 500);
        assert!(config.drift_tolerance > 0.0);
    }

    #[test]
    fn test_drift_acceptable() {
        let config = BudgetConfig::default();
        assert!(config.is_drift_acceptable(0.05));
        assert!(config.is_drift_acceptable(0.15));
        assert!(!config.is_drift_acceptable(0.20));
    }

    #[test]
    fn test_generation_heavy_detection() {
        let config = BudgetConfig::default();
        assert!(config.is_generation_heavy(0.9, 0.1));
        assert!(!config.is_generation_heavy(0.5, 0.5));
    }

    #[test]
    fn test_short_session() {
        let config = BudgetConfig::short_session();
        assert!(config.token_budget < BudgetConfig::default().token_budget);
    }

    #[test]
    fn test_long_session() {
        let config = BudgetConfig::long_session();
        assert!(config.token_budget > BudgetConfig::default().token_budget);
    }

    #[test]
    fn test_drift_status_display() {
        assert_eq!(format!("{}", DriftStatus::Balanced), "✓ BALANCED");
        assert_eq!(
            format!("{}", DriftStatus::GenerationHeavy),
            "⚠ GENERATION HEAVY"
        );
        assert_eq!(
            format!("{}", DriftStatus::InnovationHeavy),
            "⚡ INNOVATION HEAVY"
        );
    }
}
