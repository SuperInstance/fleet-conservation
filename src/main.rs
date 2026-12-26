//! Fleet Conservation Tracker CLI
//!
//! Command-line tool for running conservation budget analysis.

use clap::{Parser, Subcommand};
use fleet_conservation::*;

#[derive(Parser)]
#[command(name = "fleet-conservation")]
#[command(about = "🔬 Conservation law tracker: γ + η = C")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a demo with sample data
    Demo,
    /// Check if a conservation budget is balanced
    Check {
        /// Gamma (generation) value
        #[arg(short, long)]
        gamma: Option<f64>,
        /// Eta (innovation) value
        #[arg(short, long)]
        eta: Option<f64>,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Demo => run_demo(),
        Commands::Check { gamma, eta } => run_check(gamma, eta),
    }
}

fn run_demo() {
    let mut tracker = ConservationTracker::new(BudgetConfig::default());

    println!("🔬 Fleet Conservation Tracker — Demo");
    println!();

    // Phase 1: Heavy generation (reading code)
    println!("Phase 1: Reading and analyzing codebase...");
    for i in 0..5 {
        tracker.record_generation(GenerationEvent {
            tokens_used: 2000,
            duration_ms: 3000,
            tool_calls: 4,
        });
        println!("  API call {} — 2000 tokens, 3s, 4 tools", i + 1);
    }

    let phase1 = tracker.report();
    println!("\n{}", ReportFormatter::format_compact(&phase1));
    tracker.checkpoint("analysis");

    // Phase 2: Innovation (writing code)
    println!("\nPhase 2: Implementing changes...");
    tracker.record_innovation(InnovationEvent {
        files_changed: 3,
        lines_added: 120,
        lines_removed: 45,
        tests_passed: 8,
        operation_type: Some("implement".into()),
    });
    tracker.record_innovation(InnovationEvent {
        files_changed: 1,
        lines_added: 30,
        lines_removed: 10,
        tests_passed: 3,
        operation_type: Some("refactor".into()),
    });
    tracker.checkpoint("implementation");

    // Phase 3: More generation (testing/fixing)
    println!("Phase 3: Testing and fixing...");
    tracker.record_generation(GenerationEvent {
        tokens_used: 1500,
        duration_ms: 2000,
        tool_calls: 2,
    });
    tracker.record_innovation(InnovationEvent {
        files_changed: 2,
        lines_added: 15,
        lines_removed: 5,
        tests_passed: 5,
        operation_type: Some("fix".into()),
    });

    let final_report = tracker.report();
    println!();
    println!("{}", final_report);

    println!("\n--- Checkpoints ---");
    for name in &["analysis", "implementation"] {
        if let Some(cp) = tracker.get_checkpoint(name) {
            println!("  {}: {}", name, cp.summary());
        }
    }
}

fn run_check(gamma: Option<f64>, eta: Option<f64>) {
    let gamma = gamma.unwrap_or(0.0);
    let eta = eta.unwrap_or(0.0);
    let conservation = gamma + eta;
    let drift = (conservation - 1.0).abs();

    let config = BudgetConfig::default();
    let status = if drift <= config.drift_tolerance {
        DriftStatus::Balanced
    } else if gamma > eta + config.drift_tolerance {
        DriftStatus::GenerationHeavy
    } else {
        DriftStatus::InnovationHeavy
    };

    println!("γ = {:.4}", gamma);
    println!("η = {:.4}", eta);
    println!(
        "C = {:.4} {}",
        conservation,
        if drift <= 0.15 { "✓" } else { "✗" }
    );
    println!("drift = {:.4}", drift);
    println!("status = {}", status);

    if drift > config.drift_tolerance {
        println!(
            "\n⚠ Drift exceeds tolerance ({:.2})",
            config.drift_tolerance
        );
    } else {
        println!("\n✓ Within conservation bounds");
    }
}
