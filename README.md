# bd-monitor

<img align="right" src="assets/repo-mark.svg" width="96" height="96" alt="Baby Dragon system monitor mark">

**Native Baby Dragon system monitor** with live Linux resource observations,
history graphs, per-logical-core CPU readings, AMD GPU temperature and VRAM,
disk/network throughput, and searchable process tree.

```sh
cargo build --locked
./target/debug/bd-monitor
```

The [Baby Dragon checkout map](https://github.com/vesper-dynamics/baby-dragon)
provides the sibling dependencies. This app reuses bd-fetch, bd-process,
bd-search and bd-gui rather than implementing separate foundations.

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

[Architecture](docs/architecture.md) · [Handoff](HANDOFF.md) · [Roadmap](ROADMAP.md)
