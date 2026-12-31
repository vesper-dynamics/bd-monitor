# Working on bd-monitor

Show live system and process use.

Follow the [shared rules](../baby-dragon/AGENTS.md). [HANDOFF.md](HANDOFF.md) says what is true now.

**Start in** [docs/architecture.md](docs/architecture.md).

**Rules here**

- Keep interval math and OS adapters separate from GPUI.
- Missing counters, PID reuse, resets and partial coverage are explicit.
- Never read argv, environ, address details or user files.
- TERM is reviewed, same-user and pidfd-bound. No escalation or forced kill.
- Tests signal only children they started.
