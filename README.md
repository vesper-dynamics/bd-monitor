# bd-monitor

<img align="right" src="assets/icons/hicolor/256x256/apps/org.babydragon.monitor.png" width="112" height="112" alt="Baby Dragon system monitor mark">

**A native Linux system monitor with clear live CPU, GPU, memory, disk, network and process views.**

Part of [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon), built in Rust using GPUI and shared suite components.

**Status:** active development (0.5.0-dev). Read-only observation and reviewed process termination work; hardware coverage and performance validation continue.

![Baby Dragon Monitor overview with CPU history, per-core graphs, GPU utilization and memory figures](assets/screenshots/main.png)

*Actual application running in a private nested Wayland session, using synthetic system counters. None of the shown readings come from a personal computer.*

## Try it

Use the [Baby Dragon checkout map](https://github.com/vesper-dynamics/baby-dragon) for compatible sibling checkouts of bd-fetch, bd-process, bd-search, bd-gui and their dependencies. Build on Linux with the pinned Rust toolchain.

```sh
cargo build --locked
./target/debug/bd-monitor
```

## Features

- Overview: CPU, memory and primary GPU histories; per-core utilization histories;
  GPU utilization, VRAM, edge/hotspot/memory temperature; memory and swap.
- Processes: sortable CPU/RSS/PID/name, parent and thread count, fuzzy search
  and tree mode. Process CPU percentage is relative to one logical CPU.
- Disk & Network: rates per whole block device/interface. Layered disks may
  overlap; no summed double-counted rate or network address collection.
- Pause/resume and shared live themes; regular draggable window controls.
- Termination is opt-in: select a process, review, and send SIGTERM to its
  verified pidfd. Same-user non-root only, protected PIDs rejected, no
  forced kill, group signal, escalation, or PID-only fallback.

First interval and counter resets are unavailable, not zero. CPU totals do
not double-count guest ticks. Sampling takes place off the UI thread; history
is bounded and not persisted. No command line, environment, IP address,
serial, or process executable path is read.

## Verify

`./scripts/check` runs synthetic tests, one deliberately spawned disposable
child termination test, and a headless window. `./scripts/visual-smoke` uses
a private virtual Wayland session and **only synthetic fixture data**.
`./target/debug/bd-monitor --sample-check` checks actual aggregate counters
and prints counts, not process names. Never install or launch against the
host desktop implicitly.

[Architecture](docs/architecture.md) · [Handoff](HANDOFF.md) · [Roadmap](ROADMAP.md) · [Repository mark](assets/repo-mark.svg)
