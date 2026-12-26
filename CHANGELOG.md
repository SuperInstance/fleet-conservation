# Changelog

## 0.2.0

Breaking:
- New status `Unknown` for an empty tracker or an unusable configuration.
- The status now compares γ with η using `generation_warning_ratio`; any drift used to be reported as generation heavy. Drift is reported separately.
- `ConservationReport` has a `drift_tolerance` field and saves `session_duration`.
- `check` in the command line tool requires both values, each in [0, 1].

Fixed:
- The full report used a fixed tolerance of 0.15.
- Large counts saturate instead of overflowing.

## 0.1.0

First release.
