//! Integration tests for fleet-conservation
//!
//! Tests the full pipeline from event recording through report generation,
//! including forgecode hook integration patterns.

use fleet_conservation::*;

#[test]
fn test_full_session_lifecycle() {
    let mut tracker = ConservationTracker::new(BudgetConfig::default());

    // Simulate a typical agent session

    // 1. Start: reading context
    tracker.record_generation(GenerationEvent {
        tokens_used: 3000,
        duration_ms: 5000,
        tool_calls: 5,
    });

    let after_read = tracker.report();
    assert!(after_read.gamma > 0.0);
    assert_eq!(after_read.eta, 0.0);

    // 2. Implementation
    tracker.record_innovation(InnovationEvent {
        files_changed: 4,
        lines_added: 200,
        lines_removed: 50,
        tests_passed: 10,
        operation_type: Some("create".into()),
    });

    let after_impl = tracker.report();
    assert!(after_impl.eta > 0.0);

    // 3. Debugging loop (generation heavy)
    for _ in 0..5 {
        tracker.record_generation(GenerationEvent {
            tokens_used: 1500,
            duration_ms: 2000,
            tool_calls: 3,
        });
    }

    let after_debug = tracker.report();
    // Debugging should increase gamma
    assert!(after_debug.gamma > after_impl.gamma);

    // 4. Fix
    tracker.record_innovation(InnovationEvent {
        files_changed: 1,
        lines_added: 5,
        lines_removed: 3,
        tests_passed: 3,
        operation_type: Some("fix".into()),
    });

    let final_report = tracker.report();
    let json = final_report.to_json();
    assert!(json.contains("\"gamma\""));
    assert!(json.contains("\"eta\""));
    assert!(final_report.total_tokens > 0);
    assert!(final_report.files_changed > 0);
    assert!(final_report.unique_operations >= 2);
}

#[test]
fn test_generation_heavy_session() {
    let mut tracker = ConservationTracker::new(BudgetConfig::default());

    // Agent reads a lot but produces nothing — enough to saturate gamma
    for _ in 0..5 {
        tracker.record_generation(GenerationEvent {
            tokens_used: 5000,
            duration_ms: 10000,
            tool_calls: 40,
        });
    }

    let report = tracker.report();
    assert!(matches!(report.status, DriftStatus::GenerationHeavy));

    let warning = report.warning_message(0.15);
    assert!(warning.is_some());
}

#[test]
fn test_innovation_heavy_session() {
    let mut tracker = ConservationTracker::new(BudgetConfig {
        token_budget: 100_000,
        line_budget: 50,
        test_budget: 5,
        diversity_budget: 3,
        ..BudgetConfig::default()
    });

    // Small generation, lots of output
    tracker.record_generation(GenerationEvent {
        tokens_used: 100,
        duration_ms: 100,
        tool_calls: 1,
    });

    tracker.record_innovation(InnovationEvent {
        files_changed: 10,
        lines_added: 300,
        lines_removed: 100,
        tests_passed: 20,
        operation_type: Some("refactor".into()),
    });

    let report = tracker.report();
    assert!(report.eta > report.gamma);
}

#[test]
fn test_balanced_session() {
    let mut tracker = ConservationTracker::new(BudgetConfig::default());

    // Roughly balanced: moderate generation, moderate innovation
    tracker.record_generation(GenerationEvent {
        tokens_used: 5000,
        duration_ms: 10000,
        tool_calls: 20,
    });
    tracker.record_innovation(InnovationEvent {
        files_changed: 5,
        lines_added: 150,
        lines_removed: 40,
        tests_passed: 15,
        operation_type: Some("implement".into()),
    });

    let report = tracker.report();
    // Conservation should be reasonable
    assert!(report.conservation > 0.0);
    assert!(report.drift < 1.0);
}

#[test]
fn test_checkpoint_comparison() {
    let mut tracker = ConservationTracker::new(BudgetConfig::default());

    // Phase 1: Generation only
    tracker.record_generation(GenerationEvent {
        tokens_used: 3000,
        duration_ms: 5000,
        tool_calls: 10,
    });
    tracker.checkpoint("phase1");

    // Phase 2: Innovation only
    tracker.record_innovation(InnovationEvent {
        files_changed: 5,
        lines_added: 100,
        lines_removed: 30,
        tests_passed: 10,
        operation_type: Some("implement".into()),
    });
    tracker.checkpoint("phase2");

    let p1 = tracker.get_checkpoint("phase1").unwrap();
    let p2 = tracker.get_checkpoint("phase2").unwrap();

    // Phase1 has gamma > 0, eta = 0
    assert!(p1.gamma > 0.0);
    assert_eq!(p1.eta, 0.0);
    // Phase2 has higher eta than phase1
    assert!(p2.eta > p1.eta);
    assert!(p2.files_changed > p1.files_changed);
}

#[test]
fn test_multiple_innovation_types() {
    let mut tracker = ConservationTracker::new(BudgetConfig::default());

    let ops = vec!["create", "refactor", "fix", "optimize", "document"];
    for op in ops {
        tracker.record_innovation(InnovationEvent {
            files_changed: 1,
            lines_added: 20,
            lines_removed: 5,
            tests_passed: 2,
            operation_type: Some(op.to_string()),
        });
    }

    let report = tracker.report();
    assert_eq!(report.unique_operations, 5);
    assert_eq!(report.files_changed, 5);
}

#[test]
fn test_config_presets() {
    let short = BudgetConfig::short_session();
    let long = BudgetConfig::long_session();
    let ci = BudgetConfig::ci_pipeline();

    assert!(short.token_budget < long.token_budget);
    assert!(ci.token_budget < long.token_budget);
    assert!(short.call_budget < long.call_budget);
}

#[test]
fn test_forgecode_hook_pattern() {
    // This test demonstrates how the tracker would be used
    // as a forgecode hook integration.
    //
    // In forgecode, hooks receive LifecycleEvent variants and can
    // mutate the Conversation. Here we simulate the tracking pattern.

    let mut tracker = ConservationTracker::new(BudgetConfig::default());

    // Simulate: on_request → record generation
    tracker.record_generation(GenerationEvent {
        tokens_used: 2000,
        duration_ms: 3000,
        tool_calls: 3,
    });

    // Simulate: on_toolcall_end (file edit tool) → record innovation
    tracker.record_innovation(InnovationEvent {
        files_changed: 2,
        lines_added: 80,
        lines_removed: 20,
        tests_passed: 5,
        operation_type: Some("file_edit".into()),
    });

    // Simulate: on_end → print report
    let report = tracker.report();
    assert!(report.gamma > 0.0);
    assert!(report.eta > 0.0);

    // Check for drift warning
    if let Some(warning) = report.warning_message(0.15) {
        // In a real hook, this would be injected into the conversation
        // or logged as a warning
        assert!(!warning.is_empty());
    }
}

#[test]
fn test_report_serialization_roundtrip() {
    let mut tracker = ConservationTracker::new(BudgetConfig::default());
    tracker.record_generation(GenerationEvent {
        tokens_used: 1000,
        duration_ms: 500,
        tool_calls: 2,
    });
    tracker.record_innovation(InnovationEvent {
        files_changed: 1,
        lines_added: 50,
        lines_removed: 10,
        tests_passed: 3,
        operation_type: Some("test".into()),
    });

    let report = tracker.report();
    let json = report.to_json();

    // Verify JSON is parseable
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["total_tokens"], 1000);
    assert_eq!(parsed["files_changed"], 1);
    assert_eq!(parsed["unique_operations"], 1);
}

#[test]
fn test_reset_clears_everything() {
    let mut tracker = ConservationTracker::new(BudgetConfig::default());

    tracker.record_generation(GenerationEvent {
        tokens_used: 5000,
        duration_ms: 10000,
        tool_calls: 50,
    });
    tracker.record_innovation(InnovationEvent {
        files_changed: 10,
        lines_added: 200,
        lines_removed: 50,
        tests_passed: 20,
        operation_type: Some("test".into()),
    });
    tracker.checkpoint("before_reset");

    let before = tracker.report();
    assert!(before.total_tokens > 0);

    tracker.reset();

    let after = tracker.report();
    assert_eq!(after.total_tokens, 0);
    assert_eq!(after.total_api_calls, 0);
    assert_eq!(after.files_changed, 0);
    assert_eq!(after.tests_passed, 0);
    assert!(tracker.get_checkpoint("before_reset").is_none());
}
