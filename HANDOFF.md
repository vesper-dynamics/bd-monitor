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

## Content-first Monitor

Overview, Processes, Disk & Network and explicit live Pause/Resume share the
normal 42px draggable header; a compact fallback keeps navigation reachable.
The overview has quieter core cards and one shared graph legend. The process
termination action appears only for a selected row in the real monitor and
keeps the original pidfd review. No repeated branding/footer unless a real
action has status. Strict checks (five domain tests, headless fixture) and
private native Overview render passed. Physical dragging and long-running
sampling remain unverified.
