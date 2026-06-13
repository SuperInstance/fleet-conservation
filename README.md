# fleet-conservation

🔬 Conservation law tracker for agent operations: **γ + η = C**

## The Conservation Law

SuperInstance agents operate under a conservation law where the total budget C is split between:

- **γ (gamma)** — Generation/computation cost: tokens, API calls, wall-clock time, tool calls
- **η (eta)** — Innovation/novelty value: files changed, lines added/removed, tests passing, unique operations

When normalized: **γ + η ≈ 1.0**

### What the values mean

| Status | Meaning |
|--------|---------|
| **Balanced** (γ ≈ η) | Agent is operating efficiently — spending compute to produce value |
| **Generation Heavy** (γ >> η) | Agent is spinning — lots of compute, little output. Possibly stuck in a loop |
| **Innovation Heavy** (η >> γ) | Agent is being unusually efficient — lots of output for little compute |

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

## forgecode Integration

The tracker integrates with [forgecode's hook system](https://github.com/your-org/forgecode). The forgecode hook system provides lifecycle events:

- `Start` / `End` — session lifecycle
- `Request` / `Response` — LLM calls
- `ToolcallStart` / `ToolcallEnd` — tool execution

### Integration Pattern

```rust
use async_trait::async_trait;
use forge_domain::{EventData, EventHandle, Conversation, RequestPayload, ResponsePayload,
                   ToolcallEndPayload, EndPayload};
use fleet_conservation::{ConservationTracker, BudgetConfig, GenerationEvent, InnovationEvent};
use std::sync::Mutex;

/// A forgecode hook that tracks conservation budget.
///
/// Usage:
/// ```rust
/// let conservation_hook = Hook::default()
///     .on_request(ConservationHook::on_request(tracker.clone()))
///     .on_toolcall_end(ConservationHook::on_toolcall_end(tracker.clone()))
///     .on_end(ConservationHook::on_end(tracker.clone()));
/// ```
pub struct ConservationHook {
    tracker: Mutex<ConservationTracker>,
}

impl ConservationHook {
    pub fn new(config: BudgetConfig) -> Self {
        Self {
            tracker: Mutex::new(ConservationTracker::new(config)),
        }
    }

    /// Handler for Request events — record generation cost after each LLM call.
    ///
    /// Attach to `on_request` to track tokens and timing.
    pub fn on_request_handler(&self) -> impl EventHandle<EventData<RequestPayload>> {
        // In on_request, we know a request is about to be made
        // Record generation event with estimated cost
        |event: &EventData<RequestPayload>, _conversation: &mut Conversation| {
            // The request_count from the payload tells us how many requests
            // have been made. We record one generation event per request.
            async move { Ok(()) }
        }
    }

    /// Handler for ToolcallEnd events — record innovation when tools produce output.
    ///
    /// File edit tools, test runners, etc. count as innovation.
    pub fn on_toolcall_end_handler(&self) -> impl EventHandle<EventData<ToolcallEndPayload>> {
        |event: &EventData<ToolcallEndPayload>, _conversation: &mut Conversation| async move {
            let tool_name = event.payload.tool_call.name.as_ref();
            // File editing tools produce innovation
            let is_productive = matches!(
                tool_name,
                "write" | "edit" | "patch" | "apply_patch"
            );
            if is_productive {
                // Record innovation based on tool output
            }
            Ok(())
        }
    }

    /// Handler for End events — print the final conservation report.
    ///
    /// If drift exceeds the threshold, inject a warning into the conversation.
    pub fn on_end_handler(&self) -> impl EventHandle<EventData<EndPayload>> {
        |event: &EventData<EndPayload>, _conversation: &mut Conversation| async move {
            // In a real integration, the tracker would be accessed here
            // and the report logged or injected as a system reminder
            Ok(())
        }
    }
}
```

### Hook Wiring (conceptual)

```rust
// In your forgecode app setup:
let conservation = ConservationHook::new(BudgetConfig::default());

let hook = Hook::default()
    .on_request(conservation.on_request_handler())
    .on_toolcall_end(conservation.on_toolcall_end_handler())
    .on_end(conservation.on_end_handler());

// Combine with other hooks (doom loop detection, compaction, etc.)
let combined = hook.zip(doom_loop_hook).zip(compaction_hook);
```

## Architecture

```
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

## License

MIT
