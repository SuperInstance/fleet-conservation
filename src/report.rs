//! Report formatting and output
//!
//! Generates human-readable and machine-readable conservation reports.

use crate::DriftStatus;
use serde::{Deserialize, Serialize};
use std::fmt;

/// A snapshot of the conservation state at a point in time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConservationReport {
    /// Normalized generation cost (γ) in [0, 1].
    pub gamma: f64,
    /// Normalized innovation value (η) in [0, 1].
    pub eta: f64,
    /// γ + η (should ≈ 1.0 if conservation holds).
    pub conservation: f64,
    /// |γ + η - 1.0| — how far from conservation equilibrium.
    pub drift: f64,
    /// Current drift status.
    pub status: DriftStatus,
    /// The configuration's drift tolerance when the report was made.
    pub drift_tolerance: f64,

    // Raw generation metrics
    /// Total tokens consumed.
    pub total_tokens: u64,
    /// Total API calls made.
    pub total_api_calls: u64,
    /// Total wall-clock time in ms.
    pub total_duration_ms: u64,
    /// Total tool calls made.
    pub total_tool_calls: u32,

    // Raw innovation metrics
    /// Total files changed.
    pub files_changed: u32,
    /// Total lines added.
    pub lines_added: u32,
    /// Total lines removed.
    pub lines_removed: u32,
    /// Total tests passed.
    pub tests_passed: u32,
    /// Number of unique operation types.
    pub unique_operations: usize,

    /// Session duration.
    #[serde(with = "millis")]
    pub session_duration: chrono::Duration,
}

/// A duration saved as whole milliseconds.
mod millis {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(d: &chrono::Duration, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i64(d.num_milliseconds())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<chrono::Duration, D::Error> {
        chrono::Duration::try_milliseconds(i64::deserialize(d)?)
            .ok_or_else(|| serde::de::Error::custom("duration out of range"))
    }
}

impl ConservationReport {
    /// Return a summary line for logging.
    pub fn summary(&self) -> String {
        format!(
            "γ={:.2} η={:.2} C={:.2} drift={:.3} [{}] tokens={} calls={} files={} lines=+{}/-{} tests={}",
            self.gamma,
            self.eta,
            self.conservation,
            self.drift,
            self.status,
            self.total_tokens,
            self.total_api_calls,
            self.files_changed,
            self.lines_added,
            self.lines_removed,
            self.tests_passed,
        )
    }

    /// Return a JSON representation (for programmatic consumption).
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{{}}".into())
    }

    /// Return a pretty JSON representation.
    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{{}}".into())
    }

    /// Check if a warning should be emitted.
    pub fn should_warn(&self, drift_threshold: f64) -> bool {
        !self.drift.le(&drift_threshold)
            || matches!(
                self.status,
                DriftStatus::GenerationHeavy | DriftStatus::Unknown
            )
    }

    /// Generate a warning message if applicable.
    pub fn warning_message(&self, drift_threshold: f64) -> Option<String> {
        if !self.should_warn(drift_threshold) {
            return None;
        }

        match self.status {
            DriftStatus::GenerationHeavy => Some(format!(
                "⚠ Conservation drift detected: γ={:.2} η={:.2} — \
                 Agent is spending {} tokens and {} tool calls but only producing {} file changes \
                 and {} test passes. Consider simplifying the task or adjusting the agent's approach.",
                self.gamma,
                self.eta,
                self.total_tokens,
                self.total_tool_calls,
                self.files_changed,
                self.tests_passed,
            )),
            DriftStatus::Balanced => {
                if !self.drift.le(&drift_threshold) {
                    Some(format!(
                        "⚠ Conservation drift: C={:.3} (tolerance is 1.0 ± {drift_threshold:.2}). \
                         γ={:.2} η={:.2}",
                        self.conservation, self.gamma, self.eta,
                    ))
                } else {
                    None
                }
            }
            DriftStatus::Unknown => Some(
                "? No finding: nothing was recorded, or the configuration cannot be used."
                    .to_string(),
            ),
            DriftStatus::InnovationHeavy => Some(format!(
                "⚡ Unusually high innovation: η={:.2} vs γ={:.2} — \
                 Agent is being very efficient! {} lines changed across {} files with only {} tokens.",
                self.eta,
                self.gamma,
                u64::from(self.lines_added) + u64::from(self.lines_removed),
                self.files_changed,
                self.total_tokens,
            )),
        }
    }
}

/// Formatter for rendering conservation reports.
pub struct ReportFormatter;

impl ReportFormatter {
    /// Format a full report for terminal display.
    pub fn format_full(report: &ConservationReport) -> String {
        let mut lines = Vec::new();

        lines.push("╔══════════════════════════════════════════════╗".to_string());
        lines.push("║     🔬 Conservation Law Report: γ + η = C    ║".to_string());
        lines.push("╚══════════════════════════════════════════════╝".to_string());
        lines.push(String::new());

        // Conservation metrics
        lines.push(format!("  γ (generation)  = {:.4}", report.gamma));
        lines.push(format!("  η (innovation)  = {:.4}", report.eta));
        lines.push(format!(
            "  C (conservation) = {:.4} {}",
            report.conservation,
            if report.drift <= report.drift_tolerance {
                "✓"
            } else {
                "✗"
            }
        ));
        lines.push(format!("  drift            = {:.4}", report.drift));
        lines.push(format!("  status           = {}", report.status));
        lines.push(String::new());

        // Generation breakdown
        lines.push("  ── Generation (γ) ──────────────────────".to_string());
        lines.push(format!("  tokens:      {}", report.total_tokens));
        lines.push(format!("  api calls:   {}", report.total_api_calls));
        lines.push(format!(
            "  duration:    {:.1}s",
            report.total_duration_ms as f64 / 1000.0
        ));
        lines.push(format!("  tool calls:  {}", report.total_tool_calls));
        lines.push(String::new());

        // Innovation breakdown
        lines.push("  ── Innovation (η) ─────────────────────".to_string());
        lines.push(format!("  files changed:     {}", report.files_changed));
        lines.push(format!("  lines added:       +{}", report.lines_added));
        lines.push(format!("  lines removed:     -{}", report.lines_removed));
        lines.push(format!("  tests passed:      {}", report.tests_passed));
        lines.push(format!("  unique operations: {}", report.unique_operations));
        lines.push(String::new());

        // Visual bar
        let bar_width: usize = 40;
        let chars = |score: f64| (score.clamp(0.0, 1.0) * bar_width as f64).round() as usize;
        let gamma_chars = chars(report.gamma);
        let eta_chars = chars(report.eta);
        let empty_chars = bar_width.saturating_sub(gamma_chars + eta_chars);

        lines.push("  γ ████████████████████░░░░░░░░░░░░░░░░░░░░ η".to_string());
        lines.push(format!(
            "  {}{}{}",
            "█".repeat(gamma_chars.min(bar_width)),
            "░".repeat(empty_chars),
            "█".repeat(eta_chars.min(bar_width - gamma_chars)),
        ));

        // Warning if needed
        if let Some(warning) = report.warning_message(report.drift_tolerance) {
            lines.push(String::new());
            lines.push(warning);
        }

        lines.join("\n")
    }

    /// Format a compact one-line report.
    pub fn format_compact(report: &ConservationReport) -> String {
        format!(
            "[{}] γ={:.2} η={:.2} C={:.2} | {}tok {}calls | {}files +{}/-{} lines | {}tests",
            report.status,
            report.gamma,
            report.eta,
            report.conservation,
            report.total_tokens,
            report.total_api_calls,
            report.files_changed,
            report.lines_added,
            report.lines_removed,
            report.tests_passed,
        )
    }
}

impl fmt::Display for ConservationReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", ReportFormatter::format_full(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BudgetConfig, ConservationTracker, DriftStatus};

    fn make_report() -> ConservationReport {
        let mut tracker = ConservationTracker::new(BudgetConfig::default());
        tracker.record_generation(crate::GenerationEvent {
            tokens_used: 1500,
            duration_ms: 2300,
            tool_calls: 3,
        });
        tracker.record_innovation(crate::InnovationEvent {
            files_changed: 2,
            lines_added: 45,
            lines_removed: 12,
            tests_passed: 4,
            operation_type: Some("implement".into()),
        });
        tracker.report()
    }

    #[test]
    fn test_summary_format() {
        let report = make_report();
        let summary = report.summary();
        assert!(summary.contains("γ="));
        assert!(summary.contains("η="));
        assert!(summary.contains("drift="));
    }

    #[test]
    fn test_json_output() {
        let report = make_report();
        let json = report.to_json();
        assert!(json.contains("gamma"));
        assert!(json.contains("eta"));
        assert!(json.starts_with('{'));
    }

    #[test]
    fn test_full_format() {
        let report = make_report();
        let formatted = ReportFormatter::format_full(&report);
        assert!(formatted.contains("Conservation Law Report"));
        assert!(formatted.contains("Generation"));
        assert!(formatted.contains("Innovation"));
    }

    #[test]
    fn test_compact_format() {
        let report = make_report();
        let formatted = ReportFormatter::format_compact(&report);
        assert!(formatted.contains("γ="));
        assert!(formatted.contains("tok"));
    }

    #[test]
    fn test_warning_generation_heavy() {
        let mut tracker = ConservationTracker::new(BudgetConfig::default());
        // Only generation, no innovation — but not fully saturated
        for _ in 0..3 {
            tracker.record_generation(crate::GenerationEvent {
                tokens_used: 2000,
                duration_ms: 5000,
                tool_calls: 15,
            });
        }
        let report = tracker.report();
        // With eta=0 and gamma>0, status should be GenerationHeavy
        assert!(matches!(report.status, crate::DriftStatus::GenerationHeavy));
        let warning = report.warning_message(0.15);
        assert!(warning.is_some());
    }

    #[test]
    fn test_no_warning_when_balanced() {
        let report = ConservationReport {
            gamma: 0.50,
            eta: 0.48,
            conservation: 0.98,
            drift: 0.02,
            status: DriftStatus::Balanced,
            drift_tolerance: 0.15,
            total_tokens: 1000,
            total_api_calls: 5,
            total_duration_ms: 2000,
            total_tool_calls: 10,
            files_changed: 3,
            lines_added: 50,
            lines_removed: 10,
            tests_passed: 5,
            unique_operations: 3,
            session_duration: chrono::Duration::seconds(60),
        };
        assert!(report.warning_message(0.15).is_none());
    }
}
