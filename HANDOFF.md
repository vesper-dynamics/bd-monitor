# Development checkpoint · 0.5.0-dev

## 2026-12-28 · Audit tightening

The reviewed pidfd termination identity is read-only after preparation, so the displayed target cannot be changed independently of the captured descriptor. The synthetic child check verifies the reviewed identity before explicit signaling.

Final overview has a history graph for each sampled logical core, with GPU
and memory cards alongside the CPU grid. All five tests, Clippy, docs,
headless and repeated private nested rendering passed. Actual aggregate
sample on the workstation passed (2 DRM cards; process view limited to
the executor PID namespace during the test).

Five tests passed: CPU and I/O interval math, PID reuse/identity, protected
targets, and real pidfd SIGTERM of one deliberately spawned test child
(no user process). Formatting and Clippy passed, native isolated GPUI window
mapped and synthetic screenshot rendered. Real physical input, long-running
performance, non-AMD GPU support and varied filesystems remain to verify.
