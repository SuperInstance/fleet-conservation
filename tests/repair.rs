use fleet_conservation::*;

fn work() -> InnovationEvent {
    InnovationEvent {
        files_changed: 1,
        lines_added: 100,
        lines_removed: 0,
        tests_passed: 5,
        operation_type: None,
    }
}

#[test]
fn nothing_recorded_is_not_a_finding() {
    let r = ConservationTracker::new(BudgetConfig::default()).report();
    assert_eq!(r.status.to_string(), "? NOT KNOWN");
}

#[test]
fn innovation_only_is_innovation_heavy() {
    let mut t = ConservationTracker::new(BudgetConfig::default());
    t.record_innovation(work());
    assert_eq!(t.report().status, DriftStatus::InnovationHeavy);
}

#[test]
fn full_format_uses_the_configured_tolerance() {
    let mut t = ConservationTracker::new(BudgetConfig::ci_pipeline());
    let mut r = t.report();
    r.drift = 0.18;
    r.status = DriftStatus::Balanced;
    let text = ReportFormatter::format_full(&r);
    let line = text
        .lines()
        .find(|l| l.contains("C (conservation)"))
        .unwrap();
    assert!(line.ends_with('✓'), "{line}");
    t.reset();
}

#[test]
fn huge_counts_saturate() {
    let mut t = ConservationTracker::new(BudgetConfig::default());
    for _ in 0..2 {
        t.record_generation(GenerationEvent {
            tokens_used: u64::MAX,
            duration_ms: u64::MAX,
            tool_calls: u32::MAX,
        });
        t.record_innovation(InnovationEvent {
            files_changed: u32::MAX,
            lines_added: u32::MAX,
            lines_removed: u32::MAX,
            tests_passed: u32::MAX,
            operation_type: None,
        });
    }
    let r = t.report();
    assert_eq!((r.gamma, r.total_tokens), (1.0, u64::MAX));
    let _ = r.to_string();
}

#[test]
fn a_bad_weight_is_not_known() {
    let t = ConservationTracker::new(BudgetConfig {
        token_weight: f64::NAN,
        ..BudgetConfig::default()
    });
    assert_eq!(t.report().status.to_string(), "? NOT KNOWN");
}

#[test]
fn a_saved_report_loads_with_its_duration() {
    let mut t = ConservationTracker::new(BudgetConfig::default());
    t.record_innovation(work());
    let mut r = t.report();
    r.session_duration = chrono::Duration::seconds(7);
    let back: ConservationReport = serde_json::from_str(&r.to_json()).unwrap();
    assert_eq!(back.session_duration, r.session_duration);
}
