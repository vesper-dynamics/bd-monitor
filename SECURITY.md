# Security

Only local bounded system counters and kernel process names are sampled;
no private command arguments or environments. Termination is an explicit,
reviewed same-user SIGTERM action bound to a pidfd; never escalate or use
a PID-only fallback. Report issues privately without personal process data.
