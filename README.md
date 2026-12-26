# fleet-conservation

🔬 Generation and innovation score tracker for agent operations: **γ + η = C**

## The idea

A session is given two scores, and C is their sum:

- **γ (gamma)** — Generation/computation cost: tokens, API calls, wall-clock time, tool calls
- **η (eta)** — Innovation/novelty value: files changed, lines added/removed, tests passing, unique operations

Each is between 0 and 1, computed from its own counts against its own budgets. Nothing forces C to be 1: `drift` says how far it is from 1.

### What the values mean

| Status | Meaning |
|--------|---------|
| **Balanced** | Neither score is more than 75% of γ + η (`generation_warning_ratio`) |
| **Generation Heavy** | γ is more than 75% — lots of compute, little recorded output |
| **Innovation Heavy** | η is more than 75% — lots of recorded output for little compute |
| **Not known** | Nothing recorded, or a weight or ratio that cannot be used |

## Quick Start

```rust
use fleet_conservation::{ConservationTracker, BudgetConfig, GenerationEvent, InnovationEvent};

let mut tracker = ConservationTracker::new(BudgetConfig::default());

// After each LLM call
tracker.record_generation(GenerationEvent {
    tokens_used: 1500,
    duration_ms: 2300,
    tool_calls: 3,
});

// After each meaningful output
tracker.record_innovation(InnovationEvent {
    files_changed: 2,
    lines_added: 45,
    lines_removed: 12,
    tests_passed: 4,
    operation_type: Some("implement".into()),
});

// Get the report
let report = tracker.report();
println!("{}", report);
```

## CLI Usage

```bash
# Run a demo
cargo run -- demo

# Check specific values
cargo run -- check --gamma 0.72 --eta 0.28
```

## Hooking it up

Call `record_generation` from your agent's after-request hook and `record_innovation` from its after-tool hook. The crate has no built-in integration with any agent framework.

## Architecture

```text
fleet-conservation/
├── src/
│   ├── lib.rs        — ConservationTracker (main API)
│   ├── gamma.rs      — Generation cost tracking (γ)
│   ├── eta.rs        — Innovation value tracking (η)
│   ├── budget.rs     — Budget config and drift detection
│   ├── report.rs     — Report formatting (terminal, JSON)
│   └── main.rs       — CLI entry point
└── tests/
    └── integration.rs — Full pipeline tests
```

## Budget Config Presets

| Preset | Tokens | Duration | Calls | Use Case |
|--------|--------|----------|-------|----------|
| `default` | 10K | 60s | 100 | General use |
| `short_session` | 2K | 10s | 20 | Quick fixes |
| `long_session` | 100K | 10m | 500 | Complex projects |
| `ci_pipeline` | 50K | 5m | 200 | CI/CD |

## Install

```sh
cargo add fleet-conservation
```

## Version history

- **0.2.0** — see `CHANGELOG.md`; release dates: see crates.io.

## License

MIT
