# Working on bd-monitor

Read [architecture](docs/architecture.md) and [HANDOFF.md](HANDOFF.md).
Keep interval math and OS adapters separate from GPUI. Missing counters,
PID reuse, resets and partial coverage are explicit. Never read argv,
environ, address details or user files. Do not signal actual user
processes in tests. TERM must be reviewed, same-user and pidfd-bound;
no escalation or forced kill. Run `./scripts/check` and private visual
smoke. Commit with Agent and Requested-by trailers.
