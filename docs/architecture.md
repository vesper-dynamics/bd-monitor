# Boundaries and units

- counters.rs parses proc CPU/disk/network counters. CPU excludes guest
  double-counting, treats idle+iowait as idle, and derives bounded
  percentage only from two monotonic samples.
- processes.rs extends bd-process bounded status data with PID/start ticks,
  parent and CPU ticks from stat. The snapshot spans time; process change
  or missing state can skip records. CPU uses elapsed seconds and kernel
  ticks per second, relative to one logical processor.
- sampler.rs owns previous samples, monotonic elapsed time and resource
  snapshots from bd-fetch. Diskstat sectors are 512 bytes. Partition rows
  are excluded where sysfs identifies them; block device rates are not summed.
- terminate.rs prepares a same-user pidfd with identity checks before and
  after open. Apply rechecks process identity and owner, then sends SIGTERM
  via the fd. PID 1, own PID, session leader and root sessions are protected.
  No signal on prepare/cancel.
- view/ owns one asynchronous worker, bounded histories, GPUI theme/virtual
  process list, modal review and reusable controls. Pausing does not sample.
  Tests use synthetic fixtures; the optional aggregate check reports counts only.
